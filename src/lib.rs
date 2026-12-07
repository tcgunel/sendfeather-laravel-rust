//! [Sendfeather](https://sendfeather.com) mail transport and API client for
//! [Laravel Rust](https://github.com/laravel/rust-framework).
//!
//! Register the provider, set `MAIL_MAILER=sendfeather` and `SENDFEATHER_API_KEY`, and every
//! `laravel::mail` send goes out through Sendfeather's HTTP API:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(sendfeather_laravel::SendfeatherServiceProvider);
//! })
//! ```
//!
//! - [`SendfeatherTransport`] is the `sendfeather` mail driver.
//! - [`SendfeatherClient`] calls the API directly, to send a raw payload or look an email's delivery up.
//! - [`options`] holds per-message settings only this transport reads, such as a stored template.
//!
//! Requests go through the framework's HTTP client, so `laravel::http::client::fake()` answers
//! them in tests. The API key is never logged and is redacted from `Debug` output.

mod client;
mod config;
mod error;
pub mod options;
mod provider;
mod transport;

pub use client::{SendfeatherClient, client};
pub use config::{DEFAULT_ENDPOINT, SendfeatherConfig, SendfeatherMailer};
pub use error::ApiError;
pub use provider::SendfeatherServiceProvider;
pub use transport::{SendfeatherTransport, payload};

/// The mail driver name, as in PHP Laravel's `'transport' => 'sendfeather'`.
pub const DRIVER: &str = "sendfeather";
