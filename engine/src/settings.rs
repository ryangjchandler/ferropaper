use std::collections::HashMap;

use jiff::civil::{Date, Time};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use url::Url;

use crate::compiler;

const MAX_LENGTH: usize = 200;
const MAX_MULTILINE_LENGTH: usize = 10_000;

/// What a plugin lets people choose in its `settings`, in the order it lists them.
#[derive(Debug, Default)]
pub struct Settings(Vec<(String, Field)>);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    label: String,
    default: Value,
    /// Something to say below it.
    hint: Option<String>,
    /// The labels of the values to choose from, for text that can't be anything else, or a list of such text.
    options: Option<Map<String, Value>>,
    /// Whether text can have several lines.
    #[serde(default)]
    multiline: bool,
    /// Whether text can be empty.
    #[serde(default)]
    optional: bool,
    format: Option<Format>,
    /// The values other settings need for this one to matter.
    when: Option<Map<String, Value>>,
    min: Option<f64>,
    max: Option<f64>,
}

/// What text has to look like.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Format {
    /// Such as `2026-12-26`.
    Date,
    /// Such as `09:30`.
    Time,
    Url,
    /// Such as `Europe/London`.
    Timezone,
}

/// A setting as a form shows it.
#[derive(Serialize)]
pub struct SettingSummary {
    name: String,
    label: String,
    default: Value,
    hint: Option<String>,
    options: Option<Vec<Choice>>,
    multiline: bool,
    format: Option<Format>,
    when: Option<Map<String, Value>>,
}

#[derive(Serialize)]
struct Choice {
    value: String,
    label: Value,
}

impl Settings {
    /// Read which settings a plugin has, without running it.
    pub fn declared(filename: &str, source: &str) -> Result<Self, String> {
        let Some(value) = compiler::declared_value(filename, source, "settings")? else {
            return Ok(Self::default());
        };
        let fields: Map<String, Value> =
            serde_json::from_value(value).map_err(|error| format!("{filename}: `settings`: {error}"))?;

        fields
            .into_iter()
            .map(|(name, field)| {
                let field: Field = serde_json::from_value(field)
                    .map_err(|error| error.to_string())
                    .and_then(Field::check)
                    .map_err(|message| format!("{filename}: `settings.{name}`: {message}"))?;

                Ok((name, field))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The value of every setting: what was chosen, or the default if there's no choice that still fits.
    pub fn values(&self, choices: &Value) -> Map<String, Value> {
        self.0
            .iter()
            .map(|(name, field)| {
                let value = choices
                    .get(name)
                    .filter(|value| field.accept(value).is_ok())
                    .unwrap_or(&field.default);

                (name.clone(), value.clone())
            })
            .collect()
    }

    /// Read a choice for one setting. It can be text for any of them, with commas between the values of a list.
    pub fn read(&self, name: &str, choice: &Value) -> Result<Value, String> {
        let (_, field) = self
            .0
            .iter()
            .find(|(other, _)| other == name)
            .ok_or_else(|| format!("There is no setting named {name}"))?;
        let value = match choice {
            Value::String(text) if field.default.is_array() => text
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .collect(),
            Value::String(_) => field.parse(Some(choice)),
            _ => choice.clone(),
        };
        field.accept(&value).map_err(|message| format!("{name}: {message}"))?;

        Ok(value)
    }

    /// Turn a submitted form into choices, with what's wrong with each setting that can't be used.
    pub fn parse(&self, form: &HashMap<String, Value>) -> (Value, Vec<(String, String)>) {
        let mut choices: Map<String, Value> = self
            .0
            .iter()
            .map(|(name, field)| (name.clone(), field.parse(form.get(name))))
            .collect();
        let mut errors = Vec::new();

        for (name, field) in &self.0 {
            let Err(message) = field.accept(&choices[name]) else {
                continue;
            };
            let is_shown = field
                .when
                .iter()
                .flatten()
                .all(|(other, value)| choices.get(other) == Some(value));

            if is_shown {
                errors.push((name.clone(), message));
            } else {
                choices[name] = field.default.clone();
            }
        }

        (choices.into(), errors)
    }

    pub fn summarize(self) -> Vec<SettingSummary> {
        self.0
            .into_iter()
            .map(|(name, field)| SettingSummary {
                default: field.default,
                name,
                label: field.label,
                hint: field.hint,
                multiline: field.multiline,
                format: field.format,
                when: field.when,
                options: field.options.map(|options| {
                    options
                        .into_iter()
                        .map(|(value, label)| Choice { value, label })
                        .collect()
                }),
            })
            .collect()
    }
}

impl Field {
    /// Turn what a form sent into this setting's type. A form leaves out switches that are off and empty lists.
    fn parse(&self, input: Option<&Value>) -> Value {
        let text = || match input {
            Some(Value::String(text)) => text.trim().replace("\r\n", "\n"),
            Some(value @ (Value::Number(_) | Value::Bool(_))) => value.to_string(),
            _ => String::new(),
        };

        match &self.default {
            Value::Number(_) => text().parse::<f64>().map(Value::from).unwrap_or_default(),
            Value::Bool(_) => matches!(text().as_str(), "on" | "true" | "1").into(),
            Value::Array(_) => match input {
                Some(Value::Array(values)) => values.clone().into(),
                _ => Value::Array(Vec::new()),
            },
            _ => text().into(),
        }
    }

    fn check(self) -> Result<Self, String> {
        if self.label.trim().is_empty() {
            return Err("`label` is empty".to_owned());
        }
        if (self.min.is_some() || self.max.is_some()) && !self.default.is_number() {
            return Err("only a number can have `min` or `max`".to_owned());
        }
        if (self.multiline || self.optional || self.format.is_some()) && !self.default.is_string() {
            return Err("only text can have `multiline`, `optional` or `format`".to_owned());
        }
        match &self.default {
            Value::Array(_) if self.options.is_none() => return Err("a list needs `options`".to_owned()),
            Value::Number(_) | Value::Bool(_) if self.options.is_some() => {
                return Err("only text and lists can have `options`".to_owned());
            }
            Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Array(_) => {}
            _ => return Err("`default` must be text, a number, true, false or a list".to_owned()),
        }
        if self.options.iter().flatten().any(|(_, label)| !label.is_string()) {
            return Err("each of the `options` needs a label".to_owned());
        }
        self.accept(&self.default)
            .map_err(|message| format!("`default`: {message}"))?;

        Ok(self)
    }

    /// Check a value, returning what to tell someone who chose it.
    fn accept(&self, value: &Value) -> Result<(), String> {
        let is_option = |text: &Value| {
            text.as_str()
                .zip(self.options.as_ref())
                .is_some_and(|(text, options)| options.contains_key(text))
        };

        match &self.default {
            Value::Number(_) => {
                let number = value
                    .as_f64()
                    .filter(|number| number.is_finite())
                    .ok_or("Enter a number.")?;

                match (self.min, self.max) {
                    (Some(min), _) if number < min => Err(format!("Enter {min} or more.")),
                    (_, Some(max)) if number > max => Err(format!("Enter {max} or less.")),
                    _ => Ok(()),
                }
            }
            Value::Bool(_) if value.is_boolean() => Ok(()),
            Value::Array(_) if value.as_array().is_some_and(|values| values.iter().all(is_option)) => Ok(()),
            Value::Bool(_) | Value::Array(_) => Err("Choose from the options.".to_owned()),
            _ => match value.as_str().unwrap_or_default() {
                _ if is_option(value) => Ok(()),
                _ if self.options.is_some() => Err("Choose one of the options.".to_owned()),
                "" if self.optional => Ok(()),
                "" => Err("Enter a value.".to_owned()),
                text => self.accept_text(text),
            },
        }
    }

    fn accept_text(&self, text: &str) -> Result<(), String> {
        let max_length = if self.multiline {
            MAX_MULTILINE_LENGTH
        } else {
            MAX_LENGTH
        };
        if text.chars().count() > max_length {
            return Err(format!("Enter {max_length} characters or fewer."));
        }

        let (is_valid, message) = match self.format {
            None => return Ok(()),
            Some(Format::Date) => (text.len() == 10 && text.parse::<Date>().is_ok(), "Enter a date."),
            Some(Format::Time) => (text.len() == 5 && text.parse::<Time>().is_ok(), "Enter a time."),
            // With several lines, each is an address...
            Some(Format::Url) => (
                text.lines()
                    .filter(|line| !line.trim().is_empty())
                    .all(|line| Url::parse(line.trim()).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))),
                "Enter a full web address, starting with https://.",
            ),
            Some(Format::Timezone) => (
                jiff::tz::TimeZone::get(text).is_ok(),
                "Enter a time zone, such as Europe/London.",
            ),
        };

        if is_valid { Ok(()) } else { Err(message.to_owned()) }
    }
}
