use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::compiler;

const MAX_LENGTH: usize = 200;

/// What a plugin lets people choose with its `settings` export, in the order it lists them.
#[derive(Debug, Default)]
pub struct Settings(Vec<(String, Field)>);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    label: String,
    default: Value,
    /// The labels of the values to choose from, for text that can't be anything else.
    options: Option<Map<String, Value>>,
    min: Option<f64>,
    max: Option<f64>,
}

/// A setting as the home page shows it.
#[derive(Serialize)]
pub struct SettingSummary {
    name: String,
    label: String,
    value: Value,
    options: Option<Vec<Choice>>,
}

#[derive(Serialize)]
struct Choice {
    value: String,
    label: Value,
}

impl Settings {
    /// Read which settings a plugin has, without running it.
    pub fn declared(filename: &str, source: &str) -> Result<Self, String> {
        let Some(value) = compiler::exported_value(filename, source, "settings")? else {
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

    /// Turn a submitted form into choices, or return what's wrong with each setting.
    pub fn parse(&self, form: &HashMap<String, Option<String>>) -> Result<Value, Vec<(String, String)>> {
        let mut choices = Map::new();
        let mut errors = Vec::new();

        for (name, field) in &self.0 {
            let text = form.get(name).and_then(Option::as_deref).unwrap_or_default().trim();
            let value = if field.default.is_number() {
                text.parse::<f64>().map(Value::from).unwrap_or_default()
            } else {
                Value::from(text)
            };

            match field.accept(&value) {
                Ok(()) => {
                    choices.insert(name.clone(), value);
                }
                Err(message) => errors.push((name.clone(), message)),
            }
        }

        if errors.is_empty() {
            Ok(choices.into())
        } else {
            Err(errors)
        }
    }

    pub fn summarize(self, choices: &Value) -> Vec<SettingSummary> {
        let mut values = self.values(choices);

        self.0
            .into_iter()
            .map(|(name, field)| SettingSummary {
                value: values.remove(&name).unwrap_or_default(),
                name,
                label: field.label,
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
    fn check(self) -> Result<Self, String> {
        if self.label.trim().is_empty() {
            return Err("`label` is empty".to_owned());
        }
        match &self.default {
            Value::String(_) if self.min.is_some() || self.max.is_some() => {
                return Err("only a number can have `min` or `max`".to_owned());
            }
            Value::Number(_) if self.options.is_some() => return Err("only text can have `options`".to_owned()),
            Value::String(_) | Value::Number(_) => {}
            _ => return Err("`default` must be text or a number".to_owned()),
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
        if self.default.is_number() {
            let number = value
                .as_f64()
                .filter(|number| number.is_finite())
                .ok_or("Enter a number.")?;

            return match (self.min, self.max) {
                (Some(min), _) if number < min => Err(format!("Enter {min} or more.")),
                (_, Some(max)) if number > max => Err(format!("Enter {max} or less.")),
                _ => Ok(()),
            };
        }

        let text = value.as_str().unwrap_or_default();
        match &self.options {
            Some(options) if !options.contains_key(text) => Err("Choose one of the options.".to_owned()),
            None if text.is_empty() => Err("Enter a value.".to_owned()),
            None if text.chars().count() > MAX_LENGTH => Err(format!("Enter {MAX_LENGTH} characters or fewer.")),
            _ => Ok(()),
        }
    }
}
