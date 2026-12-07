use std::fmt;
use std::time::Duration;

use laravel::http::client;
use laravel::time::ExactDuration;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{DEFAULT_ENDPOINT, SendfeatherConfig, redacted};
use crate::error::ApiError;

/// Calls Sendfeather's HTTP API directly: `POST /api/emails` and `GET /api/emails/{id}`.
///
/// The mail transport uses it, and an application can too, to send a payload the mail API has no
/// field for or to read an email's delivery timeline back:
///
/// ```ignore
/// let sent = sendfeather_laravel::client()
///     .send(&serde_json::json!({
///         "from": "Acme <receipts@acme.test>",
///         "to": ["person@example.com"],
///         "subject": "Your receipt",
///         "text": "Thanks for your order.",
///     }))
///     .await?;
///
/// let email = sendfeather_laravel::client().get(&sent.id).await?;
/// email["status"]; // queued, sent, delivered, bounced, ...
/// email["events"]; // the delivery timeline
/// ```
#[derive(Clone)]
pub struct SendfeatherClient {
    api_key: String,
    endpoint: String,
    timeout: ExactDuration,
}

/// Sendfeather's answer to an accepted send.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendResponse {
    /// The email's id, such as `email_...`, for [`SendfeatherClient::get`] and the dashboard.
    pub id: String,
}

impl fmt::Debug for SendfeatherClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendfeatherClient")
            .field("api_key", &redacted(&self.api_key))
            .field("endpoint", &self.endpoint)
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// A client with the application's [`SendfeatherConfig`].
///
/// # Panics
///
/// Panics outside a request, a command, a job or `Application::scope`, where there is no
/// application configuration to read.
#[must_use]
pub fn client() -> SendfeatherClient {
    SendfeatherClient::from_config(laravel::config().section::<SendfeatherConfig>())
}

impl SendfeatherClient {
    /// A client with this API key, the hosted service and a 15 second timeout.
    #[must_use]
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            endpoint: DEFAULT_ENDPOINT.to_owned(),
            timeout: ExactDuration::from(Duration::from_secs(15)),
        }
    }

    /// A client with the settings of a configuration section.
    #[must_use]
    pub fn from_config(config: &SendfeatherConfig) -> Self {
        Self::new(config.api_key.clone())
            .endpoint(config.endpoint.clone())
            .timeout(config.timeout)
    }

    /// Send requests to another Sendfeather instance.
    #[must_use]
    pub fn endpoint(mut self, endpoint: impl Into<String>) -> Self {
        let endpoint = endpoint.into();
        let endpoint = endpoint.trim_end_matches('/');
        if endpoint.is_empty() {
            DEFAULT_ENDPOINT
        } else {
            endpoint
        }
        .clone_into(&mut self.endpoint);
        self
    }

    /// Give each request this long.
    #[must_use]
    pub fn timeout(mut self, timeout: impl Into<ExactDuration>) -> Self {
        self.timeout = timeout.into();
        self
    }

    /// Use another API key.
    #[must_use]
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = api_key.into();
        self
    }

    /// The Sendfeather instance requests go to.
    #[must_use]
    pub fn base_url(&self) -> &str {
        &self.endpoint
    }

    /// Send an email from a raw API payload, as `POST /api/emails` documents it.
    ///
    /// # Errors
    ///
    /// Fails when no API key is set, when Sendfeather can't be reached, and with an [`ApiError`]
    /// in the source chain when Sendfeather refuses the email.
    pub async fn send(&self, payload: &impl Serialize) -> laravel::Result<SendResponse> {
        self.ensure_api_key()?;

        let response = client::post(format!("{}/api/emails", self.endpoint))
            .token(&self.api_key)
            .accept_json()
            .json(payload)
            .timeout(self.timeout)
            .send()
            .await?;
        if !response.successful() {
            return Err(laravel::Error::new(500, ApiError::from_response(response)));
        }

        Ok(response.json()?)
    }

    /// The email with this id: its status, recipients, content and `events`, the delivery timeline.
    ///
    /// # Errors
    ///
    /// Fails when no API key is set, when Sendfeather can't be reached, and with an [`ApiError`]
    /// in the source chain when the email isn't found or the key can't read it.
    pub async fn get(&self, id: &str) -> laravel::Result<Value> {
        self.ensure_api_key()?;

        let response = client::get(format!(
            "{}/api/emails/{}",
            self.endpoint,
            encode_segment(id)
        ))
        .token(&self.api_key)
        .accept_json()
        .timeout(self.timeout)
        .send()
        .await?;
        if !response.successful() {
            return Err(laravel::Error::new(500, ApiError::from_response(response)));
        }

        let mut body: Value = response.json()?;

        Ok(body.get_mut("data").map(Value::take).unwrap_or(body))
    }

    fn ensure_api_key(&self) -> laravel::Result<()> {
        if self.api_key.is_empty() {
            return Err(laravel::Error::msg(
                "the Sendfeather client has no API key; set `SENDFEATHER_API_KEY`",
            ));
        }

        Ok(())
    }
}

/// Percent-encode a path segment, so an id can't reach another endpoint.
fn encode_segment(segment: &str) -> String {
    segment
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
