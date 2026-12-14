//! Raised text on the top of a mesh.
//!
//! Outlines come from Roboto Regular through `ttf-parser`. Manifold extrudes
//! those contours and unites them with the part.

use ttf_parser::{Face, OutlineBuilder};

use crate::error::{CoreError, CoreResult};
use crate::meshops::{manifold_to_soup, mesh_boolean, BooleanOp};

const FONT: &[u8] = include_bytes!("../fonts/Roboto-Regular.ttf");
const CAP_MM: f64 = 8.0;

pub fn emboss_text(
    mesh: &[[[f64; 3]; 3]],
    text: &str,
    depth: f64,
) -> CoreResult<Vec<[[f64; 3]; 3]>> {
    let text = text.trim();
    if text.is_empty() {
        return Err(CoreError::Message("Type the text to emboss.".into()));
    }
    if text.chars().count() > 32 {
        return Err(CoreError::Message(
            "Emboss up to 32 characters. A longer line will not fit a typical part.".into(),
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
    let mut letters = letter_mesh(text, depth)?;
    let mut letter_min = [f64::INFINITY; 3];
    let mut letter_max = [f64::NEG_INFINITY; 3];
    for vertex in letters.iter().flatten() {
        for axis in 0..3 {
            letter_min[axis] = letter_min[axis].min(vertex[axis]);
            letter_max[axis] = letter_max[axis].max(vertex[axis]);
        }
    }
    let shift = [
        (min[0] + max[0]) / 2.0 - (letter_min[0] + letter_max[0]) / 2.0,
        (min[1] + max[1]) / 2.0 - (letter_min[1] + letter_max[1]) / 2.0,
        max[2] - letter_min[2] - 0.15,
    ];
    for triangle in &mut letters {
        for vertex in triangle.iter_mut() {
            for axis in 0..3 {
                vertex[axis] += shift[axis];
            }
        }
    }
    mesh_boolean(mesh, &letters, BooleanOp::Union)
}

fn letter_mesh(text: &str, depth: f64) -> CoreResult<Vec<[[f64; 3]; 3]>> {
    use manifold_rust::linalg::Vec2;
    use manifold_rust::manifold::Manifold;

    let face = Face::parse(FONT, 0)
        .map_err(|error| CoreError::Message(format!("Roboto could not be read: {error}")))?;
    let scale = CAP_MM / f64::from(face.units_per_em());
    let mut polygons = Vec::new();
    let mut pen = 0.0;
    for ch in text.chars() {
        let Some(id) = face.glyph_index(ch) else {
            return Err(CoreError::Message(format!(
                "Roboto has no glyph for '{ch}'."
            )));
        };
        let mut outline = GlyphOutline::default();
        face.outline_glyph(id, &mut outline);
        for contour in outline.contours {
            if contour.len() >= 3 {
                polygons.push(
                    contour
                        .into_iter()
                        .map(|point| Vec2::new((point[0] + pen) * scale, point[1] * scale))
                        .collect(),
                );
            }
        }
        pen += f64::from(face.glyph_hor_advance(id).unwrap_or(0));
    }
    if polygons.is_empty() {
        return Err(CoreError::Message(
            "That text has no outline. Add a letter or a digit.".into(),
        ));
    }
    let solid = Manifold::extrude(&polygons, depth + 0.15, 0, 0.0, Vec2::new(1.0, 1.0));
    if solid.is_empty() {
        return Err(CoreError::Message(
            "Manifold could not extrude these outlines.".into(),
        ));
    }
    manifold_to_soup(&solid)
}

#[derive(Default)]
struct GlyphOutline {
    contours: Vec<Vec<[f64; 2]>>,
    current: Vec<[f64; 2]>,
}

impl OutlineBuilder for GlyphOutline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.current.clear();
        self.current.push([f64::from(x), f64::from(y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.current.push([f64::from(x), f64::from(y)]);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let start = *self.current.last().unwrap_or(&[f64::from(x), f64::from(y)]);
        let control = [f64::from(x1), f64::from(y1)];
        let end = [f64::from(x), f64::from(y)];
        for step in 1..=8 {
            let t = f64::from(step) / 8.0;
            self.current.push(quad(start, control, end, t));
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let start = *self.current.last().unwrap_or(&[f64::from(x), f64::from(y)]);
        let a = [f64::from(x1), f64::from(y1)];
        let b = [f64::from(x2), f64::from(y2)];
        let end = [f64::from(x), f64::from(y)];
        for step in 1..=8 {
            let t = f64::from(step) / 8.0;
            self.current.push(cubic(start, a, b, end, t));
        }
    }

    fn close(&mut self) {
        if self.current.len() >= 3 {
            self.contours.push(std::mem::take(&mut self.current));
        } else {
            self.current.clear();
        }
    }
}

fn quad(a: [f64; 2], b: [f64; 2], c: [f64; 2], t: f64) -> [f64; 2] {
    let u = 1.0 - t;
    [
        u * u * a[0] + 2.0 * u * t * b[0] + t * t * c[0],
        u * u * a[1] + 2.0 * u * t * b[1] + t * t * c[1],
    ]
}

fn cubic(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2], t: f64) -> [f64; 2] {
    let u = 1.0 - t;
    [
        u * u * u * a[0] + 3.0 * u * u * t * b[0] + 3.0 * u * t * t * c[0] + t * t * t * d[0],
        u * u * u * a[1] + 3.0 * u * u * t * b[1] + 3.0 * u * t * t * c[1] + t * t * t * d[1],
    ]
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
        assert!(top > 20.5, "top {top}");
    }
}
