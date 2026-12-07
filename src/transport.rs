use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::mail::{Address, Email, SentMessage, Transport};
use serde_json::{Map, Value, json};

use crate::client::SendfeatherClient;
use crate::options::Template;

/// The `sendfeather` mail transport: sends each email with Sendfeather's `POST /api/emails`.
///
/// The provider registers it, so `MAIL_MAILER=sendfeather` or `mail::mailer("sendfeather")`
/// selects it. When Sendfeather refuses an email with a 4xx status other than 408, 409 or 429,
/// such as an unverified sending domain or a suppressed recipient, a queued email fails at once;
/// timeouts, rate limits and 5xx answers are retried by the queue.
#[derive(Debug, Clone)]
pub struct SendfeatherTransport {
    client: SendfeatherClient,
}

impl SendfeatherTransport {
    /// A transport with this API key and the hosted service.
    #[must_use]
    pub fn new(api_key: impl Into<String>) -> Self {
        Self::from_client(SendfeatherClient::new(api_key))
    }

    /// A transport that sends through this client.
    #[must_use]
    pub const fn from_client(client: SendfeatherClient) -> Self {
        Self { client }
    }

    /// The client the transport sends through.
    #[must_use]
    pub const fn client(&self) -> &SendfeatherClient {
        &self.client
    }
}

impl Transport for SendfeatherTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let body = payload(email).await?;
        let sent = self.client.send(&body).await?;

        Ok(SentMessage::new(sent.id))
    }
}

/// Map a framework [`Email`] to the body of Sendfeather's `POST /api/emails`.
///
/// Headers and tags become the `headers` and `tags` objects, and attachments are sent base64
/// encoded. Sendfeather takes one reply-to address, so only the first is sent. A
/// [`Template`] option becomes `template_id` and `variables`.
///
/// # Errors
///
/// Fails when an attachment can't be read, and for an inline image (`Message::embed`), which
/// Sendfeather's HTTP API can't send yet.
pub async fn payload(email: &Email) -> laravel::Result<Value> {
    let addresses = |list: &[Address]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
    let template = email.option::<Template>()?;

    let mut fields = Map::new();
    fields.insert("from".into(), email.from().to_string().into());
    fields.insert("to".into(), addresses(email.to()).into());

    for (field, list) in [("cc", email.cc()), ("bcc", email.bcc())] {
        if !list.is_empty() {
            fields.insert(field.into(), addresses(list).into());
        }
    }
    if let Some(reply_to) = email.reply_to().first() {
        fields.insert("reply_to".into(), reply_to.to_string().into());
    }
    if !email.subject().is_empty() || template.is_none() {
        fields.insert("subject".into(), email.subject().into());
    }
    if let Some(html) = email.html() {
        fields.insert("html".into(), html.into());
    }
    if let Some(text) = email.text() {
        fields.insert("text".into(), text.into());
    }
    if !email.headers().is_empty() {
        let headers: Map<String, Value> = email
            .headers()
            .iter()
            .map(|(name, value)| (name.clone(), value.clone().into()))
            .collect();
        fields.insert("headers".into(), headers.into());
    }
    if !email.tags().is_empty() {
        let tags: Map<String, Value> = email
            .tags()
            .iter()
            .map(|(name, value)| (name.clone(), value.clone().into()))
            .collect();
        fields.insert("tags".into(), tags.into());
    }
    if !email.attachments().is_empty() {
        let mut attachments = Vec::with_capacity(email.attachments().len());
        for attachment in email.attachments() {
            if attachment.content_id().is_some() {
                return Err(laravel::Error::msg(format!(
                    "Sendfeather's HTTP API can't send the inline image `{}` yet; attach it with `attach` instead of \
                     `embed`, link a hosted image, or send this email through the `smtp` mailer",
                    attachment.file_name(),
                )));
            }
            attachments.push(json!({
                "filename": attachment.file_name(),
                "content": STANDARD.encode(attachment.bytes().await?),
                "content_type": attachment.mime_type(),
            }));
        }
        fields.insert("attachments".into(), attachments.into());
    }
    if let Some(template) = template {
        fields.insert("template_id".into(), template.id().into());
        if !template.variables().is_empty() {
            fields.insert("variables".into(), template.variables().clone().into());
        }
    }

    Ok(Value::Object(fields))
}
