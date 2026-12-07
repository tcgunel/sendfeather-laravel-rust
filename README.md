# Sendfeather for Laravel Rust

Mail transport and API client for [Sendfeather](https://sendfeather.com) on
[Laravel Rust](https://github.com/laravel/rust-framework). It is the Rust counterpart of the
[`sendfeather/laravel`](https://github.com/tcgunel/sendfeather-laravel) PHP package and reads the
same environment variables, so an application moving from PHP keeps its `.env`.

## Why the HTTP API

Laravel Rust 0.2 ships Resend, SES, log and failover mailers, but no SMTP mailer, so this driver is
the direct way to send through Sendfeather. (A community SMTP transport pointed at
`smtp.sendfeather.com` also works.) The HTTP API has advantages of its own:

- One HTTPS round trip rather than an SMTP conversation, which is noticeable when a send blocks a request.
- It works where outbound 587/465/2525 is blocked, which is most PaaS hosts.
- It returns the Sendfeather email id, so a record can link straight to its delivery timeline.
- Refusals come back structured (an unverified domain, a suppressed recipient, a rate limit), and
  a queued email that can never be delivered fails at once instead of being retried.

## Installation

```toml
[dependencies]
sendfeather-laravel = "0.1"
```

Laravel Rust is still before 1.0 and may break its API in any minor release. This crate supports
Laravel Rust 0.2 and widens that range only after testing each new release.

Register the provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(sendfeather_laravel::SendfeatherServiceProvider);
    })
```

## Configuration

Create an API key in the Sendfeather dashboard under **API Keys** (it looks like `ulk_live_…`), then:

```env
MAIL_MAILER=sendfeather
MAIL_FROM_ADDRESS=receipts@your-verified-domain.com
MAIL_FROM_NAME="Acme"

SENDFEATHER_API_KEY=ulk_live_your_api_key
SENDFEATHER_ENDPOINT=https://sendfeather.com   # optional; a self-hosted instance's URL
SENDFEATHER_TIMEOUT=15                         # optional; seconds per request
```

The provider adds a `sendfeather` mailer unless the application defines one itself. To send some
mail through another Sendfeather project or instance, add a named mailer with its own settings:

```rust
use laravel::config::mail::MailerConfig;
use sendfeather_laravel::SendfeatherMailer;

config.mail.add_mailer(
    "marketing",
    MailerConfig::custom("sendfeather").settings(SendfeatherMailer::new().api_key(marketing_key)),
);
```

## Usage

Send mail as usual:

```rust
use laravel::mail::{self, Message};

mail::to("person@example.com")
    .send(Message::new().subject("Your receipt").text("Thanks for your order."))
    .await?;
```

The result carries the Sendfeather email id:

```rust
let sent = mail::to("person@example.com").send(message).await?;
let id = sent.id(); // Some("email_...")
```

Send a template stored in the dashboard, by its id or slug:

```rust
use sendfeather_laravel::options::Template;

mail::to("person@example.com")
    .send(Message::new().with(Template::new("welcome").variable("name", "Taylor")))
    .await?;
```

Call the API directly to send a raw payload or to read an email's delivery back:

```rust
let email = sendfeather_laravel::client().get("email_...").await?;

email["status"]; // queued, sent, delivered, bounced, ...
email["events"]; // the delivery timeline
```

When Sendfeather refuses a request, the error's source chain holds a
`sendfeather_laravel::ApiError` with the HTTP status, the message and any field errors:

```rust
if let Some(api) = error.chain().find_map(|source| source.downcast_ref::<sendfeather_laravel::ApiError>()) {
    api.status();  // 422
    api.message(); // "The from domain is not verified."
}
```

## Limits

- Sendfeather takes one reply-to address, so only the first is sent.
- Inline images (`Message::embed`) aren't supported by the HTTP API yet. Such an email fails
  before anything is sent; attach the image with `attach` or link a hosted image instead.

## Testing

Requests go through Laravel Rust's HTTP client, so `laravel::http::client::fake()` answers them:

```rust
let http = laravel::http::client::fake()
    .with("sendfeather.com/*", laravel::http::client::response().status(202).json(serde_json::json!({ "id": "email_test" })));
```

## License

MIT. See [LICENSE](LICENSE).
