use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub travel: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerPreview {
    pub layer_index: u32,
    pub layer_count: u32,
    pub z: f64,
    pub segments: Vec<Segment>,
    pub truncated: bool,
}

const SEGMENT_CAP: usize = 20_000;

/// Preview one layer of absolute (G90) G-code. Relative motion is rejected
/// rather than drawn in the wrong place.
pub fn parse_layer(gcode: &str, layer_index: u32) -> CoreResult<LayerPreview> {
    let mut layers: Vec<(f64, Vec<Segment>)> = Vec::new();
    let mut x = 0.0;
    let mut y = 0.0;
    let mut z = 0.0;
    let mut e = 0.0;
    let mut absolute_e = true;
    let mut current: Vec<Segment> = Vec::new();
    let mut saw_move = false;

    for raw in gcode.lines() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let code = line.split_whitespace().next().unwrap_or("");
        if code == "G91" {
            return Err(CoreError::Message(
                "This G-code switches to relative motion (G91). MySlicer previews absolute motion only.".into(),
            ));
        }
        if code == "M83" {
            absolute_e = false;
            continue;
        }
        if code == "M82" {
            absolute_e = true;
            continue;
        }
        if code != "G0" && code != "G1" && code != "G00" && code != "G01" {
            continue;
        }
        let mut nx = x;
        let mut ny = y;
        let mut nz = z;
        let mut ne = e;
        let mut has_e = false;
        for word in line.split_whitespace().skip(1) {
            let (axis, number) = split_word(word)?;
            match axis {
                'X' => nx = number,
                'Y' => ny = number,
                'Z' => nz = number,
                'E' => {
                    has_e = true;
                    ne = if absolute_e { number } else { e + number };
                }
                'F' => {}
                _ => {}
            }
        }
        if (nz - z).abs() > 1e-6 && saw_move {
            layers.push((z, std::mem::take(&mut current)));
        }
        let travel = !has_e || ne <= e + 1e-9;
        if (nx - x).abs() > 1e-9 || (ny - y).abs() > 1e-9 {
            current.push(Segment {
                x1: x,
                y1: y,
                x2: nx,
                y2: ny,
                travel,
            });
            saw_move = true;
        }
        x = nx;
        y = ny;
        z = nz;
        e = ne;
    }
    layers.push((z, current));
    let layer_count = u32::try_from(layers.len()).unwrap_or(u32::MAX);
    if layers.is_empty() {
        return Err(CoreError::Message(
            "The G-code has no toolpath to preview.".into(),
        ));
    }
    if layer_index >= layer_count {
        return Err(CoreError::Message(format!(
            "Layer {layer_index} is past the end. This file has {layer_count} layers."
        )));
    }
    let (z, mut segments) = layers.into_iter().nth(layer_index as usize).unwrap();
    let truncated = segments.len() > SEGMENT_CAP;
    if truncated {
        segments.truncate(SEGMENT_CAP);
    }
    Ok(LayerPreview {
        layer_index,
        layer_count,
        z,
        segments,
        truncated,
    })
}

fn strip_comment(line: &str) -> &str {
    line.split(';').next().unwrap_or(line)
}

fn split_word(word: &str) -> CoreResult<(char, f64)> {
    let mut chars = word.chars();
    let Some(axis) = chars.next() else {
        return Err(CoreError::Message("Empty G-code word.".into()));
    };
    let text: String = chars.collect();
    if text.is_empty() {
        return Ok((axis, 0.0));
    }
    let number = text
        .parse::<f64>()
        .map_err(|_| CoreError::Message(format!("Could not read G-code value '{word}'.")))?;
    if !number.is_finite() {
        return Err(CoreError::Message(format!(
            "G-code value '{word}' is not finite."
        )));
    }
    Ok((axis, number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_layers_on_z_and_marks_travels() {
        let gcode = "\
G90\n\
G1 Z0.2 F1000\n\
G1 X10 Y0 E1\n\
G1 X10 Y10 E2\n\
G0 X0 Y0\n\
G1 Z0.4\n\
G1 X5 Y5 E3\n";
        let first = parse_layer(gcode, 0).unwrap();
        assert_eq!(first.layer_count, 2);
        assert!((first.z - 0.2).abs() < 1e-9);
        assert_eq!(first.segments.len(), 3);
        assert!(!first.segments[0].travel);
        assert!(first.segments[2].travel);
        let second = parse_layer(gcode, 1).unwrap();
        assert!((second.z - 0.4).abs() < 1e-9);
        assert_eq!(second.segments.len(), 1);
    }

    #[test]
    fn rejects_relative_motion() {
        let error = parse_layer("G91\nG1 X1 Y1 E0.1\n", 0).unwrap_err();
        assert!(error.to_string().contains("G91"));
    }
}
