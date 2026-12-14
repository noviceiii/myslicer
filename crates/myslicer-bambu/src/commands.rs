use serde_json::{json, Value};

use crate::error::ProtocolError;

pub fn ams_mapping(slots: &[i32]) -> Result<Vec<i32>, ProtocolError> {
    if slots.len() > 4 {
        return Err(ProtocolError::Message(format!(
            "This print uses {} filament slots. The LAN print command in MySlicer 0.1.0 supports up to 4.",
            slots.len()
        )));
    }
    if slots.iter().any(|slot| *slot < 0 || *slot > 255) {
        return Err(ProtocolError::Message(
            "An AMS slot number is outside 0 to 255.".into(),
        ));
    }
    let mut mapping = vec![-1; 5];
    let start = 5 - slots.len();
    for (offset, slot) in slots.iter().enumerate() {
        mapping[start + offset] = *slot;
    }
    Ok(mapping)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreparedSend {
    pub remote_name: String,
    pub md5_hex: String,
    pub payload: Value,
}

pub fn prepare_project_file(
    file_name: &str,
    bytes: &[u8],
    plate: u32,
    slots: &[i32],
    sequence: &str,
) -> Result<PreparedSend, ProtocolError> {
    if plate == 0 {
        return Err(ProtocolError::Message("Plate numbers start at 1.".into()));
    }
    let remote_name = sanitize_remote_name(file_name)?;
    let mapping = if slots.is_empty() {
        None
    } else {
        Some(ams_mapping(slots)?)
    };
    let md5_hex = format!("{:x}", md5::compute(bytes));
    let ams_mapping = match &mapping {
        Some(slots) => Value::from(slots.clone()),
        None => Value::String(String::new()),
    };
    let payload = json!({
        "print": {
            "sequence_id": sequence,
            "command": "project_file",
            "param": format!("Metadata/plate_{plate}.gcode"),
            "project_id": "0",
            "profile_id": "0",
            "task_id": "0",
            "subtask_id": "0",
            "subtask_name": "",
            "file": remote_name,
            "url": format!("ftp:///{remote_name}"),
            "md5": md5_hex,
            "timelapse": false,
            "bed_type": "auto",
            "bed_levelling": true,
            "flow_cali": false,
            "vibration_cali": false,
            "layer_inspect": false,
            "use_ams": mapping.is_some(),
            "ams_mapping": ams_mapping,
        }
    });
    Ok(PreparedSend {
        remote_name,
        md5_hex,
        payload,
    })
}

pub fn control_payload(command: &str, sequence: &str) -> Result<Value, ProtocolError> {
    match command {
        "pause" | "resume" | "stop" => Ok(json!({
            "print": {
                "sequence_id": sequence,
                "command": command,
                "param": ""
            }
        })),
        "pushall" => Ok(json!({
            "pushing": {
                "sequence_id": sequence,
                "command": "pushall",
                "version": 1,
                "push_target": 1
            }
        })),
        other => Err(ProtocolError::Message(format!(
            "Unknown printer command '{other}'."
        ))),
    }
}

pub fn sanitize_remote_name(file_name: &str) -> Result<String, ProtocolError> {
    if file_name.contains('/') || file_name.contains('\\') || file_name.contains("..") {
        return Err(ProtocolError::Message(format!(
            "Printer file name '{file_name}' must be a single .3mf or .gcode.3mf name, not a path."
        )));
    }
    let name = file_name;
    let ok = !name.is_empty()
        && (name.ends_with(".gcode.3mf") || name.ends_with(".3mf"))
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_');
    if !ok {
        return Err(ProtocolError::Message(format!(
            "Printer file name '{file_name}' is not a plain .3mf or .gcode.3mf name."
        )));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_and_two_color_mappings_follow_the_published_shape() {
        assert_eq!(ams_mapping(&[2]).unwrap(), vec![-1, -1, -1, -1, 2]);
        assert_eq!(ams_mapping(&[0, 1]).unwrap(), vec![-1, -1, -1, 0, 1]);
    }

    #[test]
    fn rejects_a_fifth_color_instead_of_truncating() {
        let error = ams_mapping(&[0, 1, 2, 3, 4]).unwrap_err();
        assert!(error.to_string().contains("up to 4"));
    }

    #[test]
    fn project_file_payload_and_md5() {
        let prepared = prepare_project_file("job.gcode.3mf", b"abc", 1, &[0], "7").unwrap();
        assert_eq!(prepared.md5_hex, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(prepared.payload["print"]["url"], "ftp:///job.gcode.3mf");
        assert_eq!(prepared.payload["print"]["param"], "Metadata/plate_1.gcode");
        assert_eq!(prepared.payload["print"]["use_ams"], true);
        assert_eq!(prepared.payload["print"]["sequence_id"], "7");
        let plain = prepare_project_file("job.3mf", b"abc", 1, &[], "0").unwrap();
        assert_eq!(plain.payload["print"]["ams_mapping"], "");
        assert_eq!(plain.payload["print"]["use_ams"], false);
    }

    #[test]
    fn rejects_path_traversal_in_the_upload_name() {
        assert!(sanitize_remote_name("../x.3mf").is_err());
        assert!(sanitize_remote_name("folder/x.3mf").is_err());
        assert!(sanitize_remote_name("job.gcode.3mf").is_ok());
    }
}
