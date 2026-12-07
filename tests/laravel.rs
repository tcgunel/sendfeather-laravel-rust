//! Sends through the framework's mailer, with the framework's HTTP fake standing in for Sendfeather.
#![allow(clippy::unused_async)]

use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::http::client::{self, Request};
use laravel::mail::{self, Attachment, Message, SentMessage, Transport};
use laravel::testing::prelude::*;
use sendfeather_laravel::options::Template;
use sendfeather_laravel::{
    ApiError, SendfeatherClient, SendfeatherConfig, SendfeatherMailer, SendfeatherServiceProvider,
    SendfeatherTransport,
};
use serde_json::{Value, json};

const KEY: &str = "ulk_live_test_key_123";
const ENDPOINT: &str = "https://feather.test";

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(SendfeatherServiceProvider);
        })
        .with_envs([
            ("MAIL_MAILER", "sendfeather"),
            ("MAIL_FROM_ADDRESS", "receipts@acme.test"),
            ("MAIL_FROM_NAME", "Acme"),
            ("SENDFEATHER_API_KEY", KEY),
            ("SENDFEATHER_ENDPOINT", ENDPOINT),
        ])
}

fn accepted(id: &str) -> client::FakeResponse {
    client::response()
        .status(202)
        .json(json!({ "id": id, "object": "email" }))
}

fn body(request: &Request) -> Value {
    request.json().expect("the request has a JSON body")
}

#[laravel::test]
async fn the_config_section_reads_the_php_package_variables() {
    let app = configure().with_env("SENDFEATHER_TIMEOUT", "5").create();

    let section = app.config().section::<SendfeatherConfig>().clone();

    assert_eq!(section.api_key, KEY);
    assert_eq!(section.endpoint, ENDPOINT);
    assert_eq!(std::time::Duration::from(section.timeout).as_secs(), 5);
    assert!(!format!("{section:?}").contains(KEY));
}

#[laravel::test]
async fn the_endpoint_and_timeout_have_defaults() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(SendfeatherServiceProvider);
        })
        .create();

    let section = app.config().section::<SendfeatherConfig>();

    assert_eq!(section.endpoint, "https://sendfeather.com");
    assert_eq!(std::time::Duration::from(section.timeout).as_secs(), 15);
    assert_eq!(section.api_key, "");
}

#[laravel::test]
async fn the_provider_defines_the_sendfeather_mailer() {
    let app = configure().create();

    assert_eq!(app.config().mail.default, "sendfeather");
    assert_eq!(
        app.config().mail.mailers["sendfeather"].driver(),
        "sendfeather"
    );
}

#[laravel::test]
async fn a_send_posts_the_email_to_sendfeather() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        let http = client::fake().with("feather.test/*", accepted("email_abc123"));

        let sent = mail::to(("taylor@example.com", "Taylor"))
            .cc("cc@example.com")
            .bcc("bcc@example.com")
            .send(
                Message::new()
                    .subject("Your receipt")
                    .reply_to(["billing@acme.test", "second@acme.test"])
                    .html("<p>Thanks</p>")
                    .text("Thanks")
                    .to("second@example.com")
                    .header("X-Entity-Ref-ID", "42")
                    .tag("campaign", "launch")
                    .attach(Attachment::from_bytes("hello", "notes.txt")),
            )
            .await?;

        assert_eq!(sent.id(), Some("email_abc123"));
        http.assert_sent_count(1);

        let request = &http.sent()[0];
        assert_eq!(request.method(), "POST");
        assert_eq!(request.url(), "https://feather.test/api/emails");
        assert!(request.has_header("authorization", &format!("Bearer {KEY}")));
        assert!(request.has_header("accept", "application/json"));

        let body = body(request);
        assert_eq!(body["from"], "Acme <receipts@acme.test>");
        let mut to: Vec<String> = serde_json::from_value(body["to"].clone()).unwrap();
        to.sort();
        assert_eq!(to, ["Taylor <taylor@example.com>", "second@example.com"]);
        assert_eq!(body["cc"], json!(["cc@example.com"]));
        assert_eq!(body["bcc"], json!(["bcc@example.com"]));
        assert_eq!(body["reply_to"], "billing@acme.test");
        assert_eq!(body["subject"], "Your receipt");
        assert_eq!(body["html"], "<p>Thanks</p>");
        assert_eq!(body["text"], "Thanks");
        assert_eq!(body["headers"]["X-Entity-Ref-ID"], "42");
        assert_eq!(body["tags"], json!({ "campaign": "launch" }));
        assert_eq!(
            body["attachments"],
            json!([{ "filename": "notes.txt", "content": "aGVsbG8=", "content_type": "text/plain" }])
        );
        assert!(body.get("template_id").is_none());

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_template_option_sends_the_template_and_its_variables() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        let http = client::fake().with("feather.test/*", accepted("email_tpl"));

        mail::to("a@example.com")
            .send(
                Message::new().with(
                    Template::new("welcome")
                        .variable("name", "Taylor")
                        .variable("credits", 3),
                ),
            )
            .await?;

        let body = body(&http.sent()[0]);
        assert_eq!(body["template_id"], "welcome");
        assert_eq!(body["variables"], json!({ "name": "Taylor", "credits": 3 }));
        assert!(
            body.get("subject").is_none(),
            "the template supplies the subject"
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_named_mailer_can_use_its_own_key_and_instance() -> laravel::Result<()> {
    let app = configure()
        .with_config(|config, _| {
            config.mail.add_mailer(
                "marketing",
                MailerConfig::custom("sendfeather").settings(
                    SendfeatherMailer::new()
                        .api_key("ulk_live_marketing")
                        .endpoint("https://mail.self-hosted.test/"),
                ),
            );
        })
        .create();

    app.scope(async || {
        let http = client::fake().with("self-hosted.test/*", accepted("email_m"));

        mail::mailer("marketing")
            .to("a@example.com")
            .send(Message::new().subject("Hi").text("Hi"))
            .await?;

        let request = &http.sent()[0];
        assert_eq!(request.url(), "https://mail.self-hosted.test/api/emails");
        assert!(request.has_header("authorization", "Bearer ulk_live_marketing"));

        Ok(())
    })
    .await
}

async fn failing_send(status: u16, answer: Value) -> (laravel::Error, usize) {
    let app = configure().create();

    app.scope(async || {
        let http = client::fake().with(
            "feather.test/*",
            client::response().status(status).json(answer),
        );
        let error = mail::to("a@example.com")
            .send(Message::new().subject("Hi").text("Hi"))
            .await
            .map(drop)
            .unwrap_err();

        (error, http.sent().len())
    })
    .await
}

#[laravel::test]
async fn a_refusal_carries_the_api_error_and_fails_a_queued_email_at_once() {
    let (error, requests) = failing_send(
        422,
        json!({
            "message": "The from domain is not verified.",
            "errors": { "from": ["The from domain is not verified."] }
        }),
    )
    .await;

    assert_eq!(requests, 1);
    let api = error
        .chain()
        .find_map(|source| source.downcast_ref::<ApiError>())
        .expect("the error carries the API's refusal");
    assert_eq!(api.status(), 422);
    assert_eq!(api.message(), "The from domain is not verified.");
    assert_eq!(api.errors()[0].0, "from");
    assert!(
        error.to_string().contains("not verified") || format!("{error:#}").contains("not verified")
    );

    let permanent = error
        .chain()
        .filter_map(|source| source.downcast_ref::<laravel::http::client::Error>())
        .any(laravel::http::client::Error::is_permanent);
    assert!(permanent, "a 422 must not be retried");
    assert!(!format!("{error:?}").contains(KEY));
}

#[laravel::test]
async fn rate_limits_and_outages_stay_retryable() {
    for status in [429, 500, 503] {
        let (error, _) = failing_send(status, json!({ "message": "try later" })).await;
        let permanent = error
            .chain()
            .filter_map(|source| source.downcast_ref::<laravel::http::client::Error>())
            .any(laravel::http::client::Error::is_permanent);

        assert!(!permanent, "status {status} must stay retryable");
    }
}

#[laravel::test]
async fn a_missing_api_key_fails_without_calling_sendfeather() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(SendfeatherServiceProvider);
        })
        .with_env("MAIL_MAILER", "sendfeather")
        .create();

    let (error, requests) = app
        .scope(async || {
            let http = client::fake();
            let error = mail::to("a@example.com")
                .send(Message::new().subject("Hi").text("Hi"))
                .await
                .map(drop)
                .unwrap_err();

            (error, http.sent().len())
        })
        .await;

    assert!(format!("{error:#}").contains("SENDFEATHER_API_KEY"));
    assert_eq!(requests, 0);
}

#[laravel::test]
async fn an_inline_image_is_refused_before_anything_is_sent() {
    let app = configure().create();

    let (error, requests) = app
        .scope(async || {
            let http = client::fake().with("feather.test/*", accepted("never"));
            let error = mail::to("a@example.com")
                .send(
                    Message::new()
                        .subject("Hi")
                        .html("<img src=\"cid:logo\">")
                        .embed("logo", Attachment::from_bytes("png", "logo.png")),
                )
                .await
                .map(drop)
                .unwrap_err();

            (error, http.sent().len())
        })
        .await;

    assert!(format!("{error:#}").contains("inline image `logo.png`"));
    assert_eq!(requests, 0);
}

#[laravel::test]
async fn the_transport_can_be_used_on_its_own() -> laravel::Result<()> {
    let transport =
        SendfeatherTransport::from_client(SendfeatherClient::new(KEY).endpoint("https://alt.test"));
    let app = configure().create();

    let sent: SentMessage = app
        .scope(async || {
            let http = client::fake().with("alt.test/*", accepted("email_alt"));
            let email = mail::render(Message::new().subject("Hi").text("Hi").to("a@example.com"))?;
            let sent = transport.send(&email).await?;
            http.assert_sent(|request| request.url() == "https://alt.test/api/emails");

            Ok::<_, laravel::Error>(sent)
        })
        .await?;

    assert_eq!(sent.id(), Some("email_alt"));
    assert!(!format!("{transport:?}").contains(KEY));

    Ok(())
}

#[laravel::test]
async fn the_client_reads_an_emails_delivery_back() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        let http = client::fake().with(
            "feather.test/api/emails/*",
            json!({ "data": { "id": "email_abc", "status": "delivered", "events": [{ "type": "delivery" }] } }),
        );

        let email = sendfeather_laravel::client().get("email_abc").await?;

        assert_eq!(email["status"], "delivered");
        assert_eq!(email["events"][0]["type"], "delivery");
        http.assert_sent(|request| {
            request.method() == "GET"
                && request.url() == "https://feather.test/api/emails/email_abc"
                && request.has_header("authorization", &format!("Bearer {KEY}"))
        });

        let _ = sendfeather_laravel::client().get("../api-keys").await;
        http.assert_sent(|request| request.url() == "https://feather.test/api/emails/..%2Fapi-keys");

        Ok(())
    })
    .await
}
