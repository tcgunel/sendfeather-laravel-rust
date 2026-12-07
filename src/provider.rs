use laravel::config::mail::MailerConfig;
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::DRIVER;
use crate::client::SendfeatherClient;
use crate::config::{SendfeatherConfig, SendfeatherMailer};
use crate::transport::SendfeatherTransport;

/// Registers the `sendfeather` config section, a `sendfeather` mailer and the `sendfeather` mail driver.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(sendfeather_laravel::SendfeatherServiceProvider);
/// })
/// ```
///
/// Then set `MAIL_MAILER=sendfeather` and `SENDFEATHER_API_KEY`, or pick it per send with
/// `mail::mailer("sendfeather")`. The provider adds the `sendfeather` mailer only when the
/// application hasn't defined one itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct SendfeatherServiceProvider;

impl ServiceProvider for SendfeatherServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);

        if !config.mail.mailers.contains_key(DRIVER) {
            config.mail.add_mailer(DRIVER, MailerConfig::custom(DRIVER));
        }
    }

    fn register(&self, app: &mut Registrar) {
        app.mail().extend(DRIVER, async |app, definition| {
            let mut client =
                SendfeatherClient::from_config(app.config().section::<SendfeatherConfig>());
            if let Ok(mailer) = definition.settings::<SendfeatherMailer>() {
                if let Some(api_key) = &mailer.api_key {
                    client = client.api_key(api_key.clone());
                }
                if let Some(endpoint) = &mailer.endpoint {
                    client = client.endpoint(endpoint.clone());
                }
            }

            Ok(SendfeatherTransport::from_client(client))
        });
    }
}
