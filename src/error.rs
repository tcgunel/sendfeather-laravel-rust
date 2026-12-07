use std::fmt;

use laravel::http::client::{Error as HttpError, Response};
use serde_json::Value;

/// Sendfeather's refusal of a request, such as an unverified sending domain, a suppressed
/// recipient, a used-up quota or a rate limit.
///
/// Its source is the HTTP response, so a queued email that the API refused with a 4xx status
/// (other than 408, 409 and 429) fails at once, while timeouts, rate limits and 5xx answers are
/// retried by the queue. Find it in an error's source chain to read the status and the API's
/// field errors.
#[derive(Debug)]
pub struct ApiError {
    message: String,
    errors: Vec<(String, Vec<String>)>,
    response: HttpError,
}

impl ApiError {
    pub(crate) fn from_response(response: Response) -> Self {
        let body = response.json::<Value>().ok();
        let message = body
            .as_ref()
            .and_then(|body| body.get("message"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .filter(|message| !message.is_empty())
            .unwrap_or_else(|| {
                let text = response.text().trim().to_owned();
                if text.is_empty() {
                    "no error message".to_owned()
                } else {
                    text
                }
            });
        let errors = body
            .as_ref()
            .and_then(|body| body.get("errors"))
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |fields| {
                fields
                    .iter()
                    .map(|(field, messages)| {
                        let messages = match messages {
                            Value::Array(list) => list
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect(),
                            Value::String(message) => vec![message.clone()],
                            _ => Vec::new(),
                        };
                        (field.clone(), messages)
                    })
                    .collect()
            });

        Self {
            message,
            errors,
            response: HttpError::Status(Box::new(response)),
        }
    }

    /// The HTTP status Sendfeather answered with.
    #[must_use]
    pub fn status(&self) -> u16 {
        self.response
            .response()
            .map_or(0, |response| response.status().as_u16())
    }

    /// Sendfeather's explanation, such as `The from field is required.`.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The field errors of a `422` answer, as field names and their messages.
    #[must_use]
    pub fn errors(&self) -> &[(String, Vec<String>)] {
        &self.errors
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Sendfeather refused the request with HTTP {}: {}",
            self.status(),
            self.message
        )
    }
}

impl std::error::Error for ApiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.response)
    }
}
