use std::fmt;

use laravel::config::Section;
use laravel::time::ExactDuration;

/// The hosted service. A self-hosted install points `SENDFEATHER_ENDPOINT` at its own instance.
pub const DEFAULT_ENDPOINT: &str = "https://sendfeather.com";

/// The `sendfeather` configuration section, read from the environment.
///
/// The same variables as the PHP package's `config/sendfeather.php`, so an application moving
/// from PHP Laravel keeps its `.env`. Override a field in `src/app.rs` with
/// `config.section_mut::<SendfeatherConfig>().timeout = ...`.
#[derive(Clone, Section)]
pub struct SendfeatherConfig {
    /// The API key from the dashboard's **API Keys** page, such as `ulk_live_...`.
    #[env("SENDFEATHER_API_KEY")]
    pub api_key: String,
    /// The Sendfeather instance requests go to.
    #[env("SENDFEATHER_ENDPOINT", default = "https://sendfeather.com")]
    pub endpoint: String,
    /// How long one request may take.
    #[env("SENDFEATHER_TIMEOUT", seconds, default = 15)]
    pub timeout: ExactDuration,
}

impl fmt::Debug for SendfeatherConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendfeatherConfig")
            .field("api_key", &redacted(&self.api_key))
            .field("endpoint", &self.endpoint)
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// Settings of one named mailer that uses the `sendfeather` driver, overriding [`SendfeatherConfig`].
///
/// Use it to send through a second Sendfeather project or source, whose API key is another one:
///
/// ```ignore
/// use laravel::config::mail::MailerConfig;
///
/// config.mail.add_mailer(
///     "sendfeather-marketing",
///     MailerConfig::custom("sendfeather").settings(SendfeatherMailer::new().api_key(marketing_key)),
/// );
/// ```
#[derive(Clone, Default)]
pub struct SendfeatherMailer {
    /// API key for this mailer.
    pub api_key: Option<String>,
    /// Sendfeather instance for this mailer.
    pub endpoint: Option<String>,
}

impl SendfeatherMailer {
    /// Settings that override nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Send with another API key.
    #[must_use]
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    /// Send to another Sendfeather instance.
    #[must_use]
    pub fn endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = Some(endpoint.into());
        self
    }
}

impl fmt::Debug for SendfeatherMailer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendfeatherMailer")
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("endpoint", &self.endpoint)
            .finish()
    }
}

pub(crate) const fn redacted(secret: &str) -> &'static str {
    if secret.is_empty() {
        "<unset>"
    } else {
        "<redacted>"
    }
}
