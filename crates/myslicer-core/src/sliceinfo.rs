use std::collections::BTreeMap;

use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, PartialEq)]
pub struct SliceInfo {
    pub prediction_seconds: Option<u64>,
    pub filament_grams: Option<f64>,
    pub raw: BTreeMap<String, String>,
}

/// Read the `metadata key="" value=""` pairs OrcaSlicer writes into
/// `Metadata/slice_info.config`.
pub fn parse_slice_info(xml: &str) -> CoreResult<SliceInfo> {
    let mut raw = BTreeMap::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<metadata") {
        let after = &rest[start..];
        let Some(end) = after.find('>') else {
            return Err(CoreError::Message(
                "The slice info has a metadata tag that never closes.".into(),
            ));
        };
        let tag = &after[..end];
        if let (Some(key), Some(value)) = (attr(tag, "key"), attr(tag, "value")) {
            raw.insert(key, value);
        }
        rest = &after[end + 1..];
    }
    if raw.is_empty() {
        return Err(CoreError::Message(
            "The slice info did not contain any metadata. The slicer may have failed before writing a result.".into(),
        ));
    }
    let prediction_seconds = raw.get("prediction").and_then(|value| value.parse().ok());
    let filament_grams = raw
        .get("weight")
        .or_else(|| raw.get("filament_weight"))
        .and_then(|value| value.parse().ok());
    Ok(SliceInfo {
        prediction_seconds,
        filament_grams,
        raw,
    })
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let value = tag[start..].split('"').next()?;
    Some(decode_xml(value))
}

fn decode_xml(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_prediction_and_weight() {
        let xml = r#"<?xml version="1.0"?>
        <config><plate>
          <metadata key="prediction" value="3592"/>
          <metadata key="weight" value="12.5"/>
        </plate></config>"#;
        let info = parse_slice_info(xml).unwrap();
        assert_eq!(info.prediction_seconds, Some(3592));
        assert_eq!(info.filament_grams, Some(12.5));
    }
}
