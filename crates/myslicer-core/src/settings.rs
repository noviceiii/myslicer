use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Number, Value};

use crate::error::{CoreError, CoreResult};

pub const DEFAULT_CATALOG_JSON: &str = include_str!("../../../shared/settings-catalog.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Catalog {
    pub version: u32,
    pub settings: Vec<Setting>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Setting {
    pub id: String,
    pub scope: String,
    pub group: String,
    pub label: String,
    pub description: String,
    pub level: String,
    pub kind: String,
    pub default: Value,
    pub orca: String,
    pub unit: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub options: Option<Vec<SettingOption>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SettingOption {
    pub value: String,
    pub label: String,
}

pub fn catalog() -> CoreResult<Catalog> {
    serde_json::from_str(DEFAULT_CATALOG_JSON)
        .map_err(|error| CoreError::Message(format!("The settings catalog is invalid: {error}")))
}

pub fn defaults_for(catalog: &Catalog, scope: &str) -> BTreeMap<String, Value> {
    catalog
        .settings
        .iter()
        .filter(|setting| setting.scope == scope)
        .map(|setting| (setting.id.clone(), setting.default.clone()))
        .collect()
}

pub fn validate_values(
    catalog: &Catalog,
    scope: &str,
    values: &BTreeMap<String, Value>,
) -> CoreResult<()> {
    for (id, value) in values {
        let Some(setting) = catalog
            .settings
            .iter()
            .find(|setting| setting.scope == scope && setting.id == *id)
        else {
            return Err(CoreError::Message(format!(
                "Unknown {scope} setting '{id}'."
            )));
        };
        match setting.kind.as_str() {
            "bool" => {
                if !value.is_boolean() {
                    return Err(CoreError::Message(format!(
                        "{} must be on or off.",
                        setting.label
                    )));
                }
            }
            "enum" => {
                let Some(text) = value.as_str() else {
                    return Err(CoreError::Message(format!(
                        "{} has an invalid choice.",
                        setting.label
                    )));
                };
                let allowed = setting.options.as_deref().unwrap_or(&[]);
                if !allowed.iter().any(|option| option.value == text) {
                    return Err(CoreError::Message(format!(
                        "{} cannot be '{text}'.",
                        setting.label
                    )));
                }
            }
            "text" => {
                if !value.is_string() {
                    return Err(CoreError::Message(format!(
                        "{} must be text.",
                        setting.label
                    )));
                }
            }
            "number" => {
                let Some(number) = value.as_f64() else {
                    return Err(CoreError::Message(format!(
                        "{} must be a number.",
                        setting.label
                    )));
                };
                if !number.is_finite() {
                    return Err(CoreError::Message(format!(
                        "{} must be a finite number.",
                        setting.label
                    )));
                }
                if let Some(min) = setting.min {
                    if number < min {
                        return Err(CoreError::Message(format!(
                            "{} must be at least {min}.",
                            setting.label
                        )));
                    }
                }
                if let Some(max) = setting.max {
                    if number > max {
                        return Err(CoreError::Message(format!(
                            "{} must be at most {max}. The X2D cannot go higher.",
                            setting.label
                        )));
                    }
                }
            }
            other => {
                return Err(CoreError::Message(format!(
                    "Setting '{}' has an unsupported kind '{other}'.",
                    setting.id
                )));
            }
        }
    }
    Ok(())
}

pub fn export_orca_map(
    catalog: &Catalog,
    scope: &str,
    values: &BTreeMap<String, Value>,
) -> CoreResult<serde_json::Map<String, Value>> {
    validate_values(catalog, scope, values)?;
    let mut map = serde_json::Map::new();
    for setting in catalog
        .settings
        .iter()
        .filter(|setting| setting.scope == scope)
    {
        let Some(value) = values.get(&setting.id) else {
            continue;
        };
        map.insert(
            setting.orca.clone(),
            Value::String(format_orca(setting, value)?),
        );
    }
    Ok(map)
}

fn format_orca(setting: &Setting, value: &Value) -> CoreResult<String> {
    match setting.kind.as_str() {
        "bool" => Ok(if value.as_bool() == Some(true) {
            "1".into()
        } else {
            "0".into()
        }),
        "enum" | "text" => Ok(value.as_str().unwrap_or_default().to_string()),
        "number" => {
            let number = value.as_f64().unwrap_or(0.0);
            let text = if (number - number.round()).abs() < 1e-9 {
                format!("{}", number.round() as i64)
            } else {
                let raw = format!("{number:.4}");
                raw.trim_end_matches('0').trim_end_matches('.').to_string()
            };
            if setting.unit.as_deref() == Some("%") {
                Ok(format!("{text}%"))
            } else {
                Ok(text)
            }
        }
        _ => Err(CoreError::Message(format!(
            "Cannot export setting '{}'.",
            setting.id
        ))),
    }
}

pub fn number(value: f64) -> Value {
    Value::Number(Number::from_f64(value).unwrap_or_else(|| Number::from(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_reliable_x2d_defaults() {
        let catalog = catalog().unwrap();
        let values = defaults_for(&catalog, "process");
        let exported = export_orca_map(&catalog, "process", &values).unwrap();
        assert_eq!(exported.get("layer_height").unwrap(), "0.2");
        assert_eq!(exported.get("wall_loops").unwrap(), "2");
        assert_eq!(exported.get("sparse_infill_density").unwrap(), "15%");
        assert_eq!(exported.get("enable_support").unwrap(), "0");
        assert_eq!(exported.get("support_type").unwrap(), "tree(auto)");
        assert_eq!(exported.get("brim_type").unwrap(), "auto_brim");
    }

    #[test]
    fn rejects_a_nozzle_temperature_past_the_x2d_limit() {
        let catalog = catalog().unwrap();
        let mut values = defaults_for(&catalog, "filament");
        values.insert("nozzle_temperature".into(), number(340.0));
        let error = validate_values(&catalog, "filament", &values).unwrap_err();
        assert!(error.to_string().contains("at most"));
    }

    #[test]
    fn rejects_unknown_settings_instead_of_dropping_them() {
        let catalog = catalog().unwrap();
        let mut values = defaults_for(&catalog, "process");
        values.insert("not_a_real_setting".into(), Value::Bool(true));
        let error = export_orca_map(&catalog, "process", &values).unwrap_err();
        assert!(error.to_string().contains("Unknown"));
    }
}
