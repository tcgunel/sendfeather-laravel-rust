//! Sends one email through the `sendfeather` mailer.
//!
//! ```shell
//! SENDFEATHER_API_KEY=ulk_live_... MAIL_FROM_ADDRESS=you@your-verified-domain.com \
//!     cargo run --example mail -- someone@example.com
//! ```
//!
//! In a real application the provider is registered in `src/app.rs` and mail is sent from
//! handlers or jobs; this example boots a minimal application with `MAIL_MAILER=sendfeather`,
//! sends one email and reads its delivery status back.

use laravel::Application;
use laravel::mail::{self, Message};
use sendfeather_laravel::SendfeatherServiceProvider;

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let recipient = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "someone@example.com".to_owned());

    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(SendfeatherServiceProvider);
        })
        .with_env("MAIL_MAILER", "sendfeather")
        .create();

    app.scope(async || {
        let sent = mail::to(recipient.as_str())
            .send(
                Message::new()
                    .subject("Hello from Sendfeather")
                    .html("<p>Sent with <b>sendfeather-laravel</b> on Laravel Rust.</p>")
                    .text("Sent with sendfeather-laravel on Laravel Rust.")
                    .tag("campaign", "example"),
            )
            .await?;

        let id = sent.id().unwrap_or_default();
        println!("Accepted as {id}");

        let email = sendfeather_laravel::client().get(id).await?;
        println!("Status: {}", email["status"]);

        Ok(())
    })
    .await
}
