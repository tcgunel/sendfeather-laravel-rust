//! Per-message Sendfeather options, attached with `Message::with(..)` and ignored by other transports.
//!
//! ```ignore
//! use laravel::mail::Message;
//! use sendfeather_laravel::options::Template;
//!
//! let welcome = Message::new()
//!     .with(Template::new("welcome").variable("name", "Taylor"));
//! ```

use laravel::mail::TransportOption;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A template stored in the Sendfeather dashboard, by its id or slug, with the variables its
/// `{{ name }}` placeholders take.
///
/// The template supplies the subject and the body. A subject or body the message sets itself
/// still goes along, and Sendfeather uses the template's for whatever the message leaves out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Template {
    id: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    variables: Map<String, Value>,
}

impl Template {
    /// Use the template with this id or slug.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            variables: Map::new(),
        }
    }

    /// Set a template variable.
    #[must_use]
    pub fn variable(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.variables.insert(name.into(), value.into());
        self
    }

    /// The template's id or slug.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The template's variables.
    #[must_use]
    pub const fn variables(&self) -> &Map<String, Value> {
        &self.variables
    }
}

impl TransportOption for Template {
    const NAME: &'static str = "sendfeather.template";
}
