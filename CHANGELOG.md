# Changelog

## 0.1.1

- The README no longer says Laravel Rust has an SMTP mailer of its own: 0.2 ships Resend, SES,
  log and failover. The inline-image error no longer suggests an `smtp` mailer either.

## 0.1.0

- The `sendfeather` mail driver for Laravel Rust 0.2, sending through `POST /api/emails`:
  recipients, a reply-to address, subject, HTML and text bodies, custom headers, tags and
  attachments.
- `SendfeatherServiceProvider` registers the driver, the `sendfeather` config section and a
  `sendfeather` mailer. It reads the PHP package's variables: `SENDFEATHER_API_KEY`,
  `SENDFEATHER_ENDPOINT` and `SENDFEATHER_TIMEOUT`.
- Named mailers with their own API key or instance (`SendfeatherMailer`).
- The `Template` option sends a dashboard template with its variables.
- `SendfeatherClient` for raw sends and for reading an email's status and delivery timeline back.
- Refusals carry an `ApiError` with the status, message and field errors; 4xx refusals fail a
  queued email at once, while rate limits and outages are retried.
