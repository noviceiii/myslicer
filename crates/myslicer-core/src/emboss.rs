//! Raised block letters on the top of a mesh.
//!
//! The glyphs are a 3×5 bitmap, extruded by the requested depth and united
//! with the solid. This is the emboss tool: text that prints as part of the part.

use crate::calibration::box_triangles;
use crate::error::{CoreError, CoreResult};
use crate::meshops::{mesh_boolean, BooleanOp};

const CELL: f64 = 1.4;
const GAP: f64 = 0.6;

pub fn emboss_text(
    mesh: &[[[f64; 3]; 3]],
    text: &str,
    depth: f64,
) -> CoreResult<Vec<[[f64; 3]; 3]>> {
    let text = text.trim();
    if text.is_empty() {
        return Err(CoreError::Message("Type the text to emboss.".into()));
    }
    if text.chars().count() > 24 {
        return Err(CoreError::Message(
            "Emboss up to 24 characters. A longer line will not fit a typical part.".into(),
        ));
    }
    if !(0.2..=5.0).contains(&depth) {
        return Err(CoreError::Message(
            "Emboss depth must be between 0.2 mm and 5 mm.".into(),
        ));
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in mesh.iter().flatten() {
        for axis in 0..3 {
            min[axis] = min[axis].min(vertex[axis]);
            max[axis] = max[axis].max(vertex[axis]);
        }
    }
    if !min[0].is_finite() {
        return Err(CoreError::Message(
            "The mesh has no triangles to emboss.".into(),
        ));
    }
    let mut letters = Vec::new();
    let width = text.chars().count() as f64 * (3.0 * CELL + GAP) - GAP;
    let mut cursor = (min[0] + max[0]) / 2.0 - width / 2.0;
    let y0 = (min[1] + max[1]) / 2.0 - (5.0 * CELL) / 2.0;
    let z0 = max[2];
    for ch in text.chars() {
        let Some(rows) = glyph(ch) else {
            return Err(CoreError::Message(format!(
                "Emboss supports letters, digits, and spaces. '{ch}' is not one of those."
            )));
        };
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..3 {
                if bits & (1 << (2 - col)) == 0 {
                    continue;
                }
                let x = cursor + col as f64 * CELL;
                let y = y0 + (4 - row) as f64 * CELL;
                letters.extend(box_triangles(
                    [x, y, z0],
                    [x + CELL * 0.82, y + CELL * 0.82, z0 + depth],
                ));
            }
        }
        cursor += 3.0 * CELL + GAP;
    }
    if letters.is_empty() {
        return Err(CoreError::Message(
            "That text has no raised pixels. Add a letter or a digit.".into(),
        ));
    }
    mesh_boolean(mesh, &letters, BooleanOp::Union)
}

fn glyph(ch: char) -> Option<[u8; 5]> {
    Some(match ch.to_ascii_uppercase() {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b110, 0b100, 0b110, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b011, 0b001],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b110, 0b001, 0b110],
        '6' => [0b011, 0b100, 0b110, 0b101, 0b010],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b010, 0b101, 0b010, 0b101, 0b010],
        '9' => [0b010, 0b101, 0b011, 0b001, 0b110],
        ' ' => [0, 0, 0, 0, 0],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meshops::mesh_volume;
    use crate::stl::cube_triangles;

    #[test]
    fn emboss_adds_volume_on_top_of_a_cube() {
        let cube = cube_triangles(20.0);
        let before = mesh_volume(&cube).unwrap();
        let raised = emboss_text(&cube, "Hi", 1.0).unwrap();
        let after = mesh_volume(&raised).unwrap();
        assert!(after > before + 1.0, "before {before} after {after}");
        let top = raised
            .iter()
            .flatten()
            .map(|vertex| vertex[2])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((top - 21.0).abs() < 0.2, "top {top}");
    }
}
