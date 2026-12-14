use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::ProtocolError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterStatus {
    pub gcode_state: String,
    pub percent: Option<f64>,
    pub remaining_minutes: Option<u64>,
    pub layer: Option<u64>,
    pub total_layers: Option<u64>,
    pub subtask_name: String,
    pub nozzle_temp: Option<f64>,
    pub nozzle_target: Option<f64>,
    pub bed_temp: Option<f64>,
    pub bed_target: Option<f64>,
    pub chamber_temp: Option<f64>,
    pub print_error: Option<i64>,
    pub wifi_signal: Option<String>,
}

pub fn merge_report(current: &mut Value, incoming: &Value) {
    match (current, incoming) {
        (Value::Object(dst), Value::Object(src)) => {
            for (key, value) in src {
                match dst.get_mut(key) {
                    Some(existing) => merge_report(existing, value),
                    None => {
                        dst.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        (dst, src) => *dst = src.clone(),
    }
}

pub fn parse_status(value: &Value) -> Result<PrinterStatus, ProtocolError> {
    let Some(print) = value.get("print").filter(|print| print.is_object()) else {
        return Err(ProtocolError::Message(
            "The printer report has no print object.".into(),
        ));
    };
    Ok(PrinterStatus {
        gcode_state: print
            .get("gcode_state")
            .and_then(Value::as_str)
            .unwrap_or("UNKNOWN")
            .to_string(),
        percent: number_f64(print.get("mc_percent")),
        remaining_minutes: number_u64(print.get("mc_remaining_time")),
        layer: number_u64(print.get("layer_num")),
        total_layers: number_u64(print.get("total_layer_num")),
        subtask_name: print
            .get("subtask_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        nozzle_temp: number_f64(print.get("nozzle_temper")),
        nozzle_target: number_f64(print.get("nozzle_target_temper")),
        bed_temp: number_f64(print.get("bed_temper")),
        bed_target: number_f64(print.get("bed_target_temper")),
        chamber_temp: number_f64(print.get("chamber_temper")),
        print_error: number_i64(print.get("print_error")),
        wifi_signal: print
            .get("wifi_signal")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn number_f64(value: Option<&Value>) -> Option<f64> {
    value.and_then(|value| match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    })
}

fn number_u64(value: Option<&Value>) -> Option<u64> {
    number_f64(value).and_then(|number| {
        if number.is_finite() && number >= 0.0 {
            Some(number.round() as u64)
        } else {
            None
        }
    })
}

fn number_i64(value: Option<&Value>) -> Option<i64> {
    number_f64(value).and_then(|number| {
        if number.is_finite() {
            Some(number.round() as i64)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn merges_partial_reports_and_parses_status() {
        let mut current = json!({"print": {"nozzle_temper": 25.0, "gcode_state": "IDLE"}});
        merge_report(
            &mut current,
            &json!({"print": {"mc_percent": 40, "gcode_state": "RUNNING", "subtask_name": "hook"}}),
        );
        let status = parse_status(&current).unwrap();
        assert_eq!(status.gcode_state, "RUNNING");
        assert_eq!(status.percent, Some(40.0));
        assert_eq!(status.nozzle_temp, Some(25.0));
        assert_eq!(status.subtask_name, "hook");
    }

    #[test]
    fn a_report_without_print_is_an_error() {
        let error = parse_status(&json!({"info": {}})).unwrap_err();
        assert!(error.to_string().contains("print object"));
    }
}
