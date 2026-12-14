use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Write};
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::error::{CoreError, CoreResult};
use crate::geometry::Vec3;

#[derive(Debug, Clone)]
pub struct MeshObject {
    pub name: String,
    pub triangles: Vec<[Vec3; 3]>,
    /// Row-major 3x3 then translation. Identity leaves the mesh where it is.
    pub transform: [f64; 12],
    /// `(triangle index, state)` with state 1 = enforcer and 2 = blocker.
    pub support_paint: Vec<(u32, u8)>,
    pub seam_paint: Vec<u32>,
    pub fuzzy_paint: Vec<u32>,
    pub color_paint: Vec<(u32, u8)>,
    /// x, y, z, radius in the mesh coordinates, before the build transform.
    pub brim_ears: Vec<[f64; 4]>,
    /// Orca layer-height profile as repeating `z, height` pairs.
    pub layer_profile: Vec<f64>,
}

impl MeshObject {
    pub fn plain(name: impl Into<String>, triangles: Vec<[Vec3; 3]>, transform: [f64; 12]) -> Self {
        Self {
            name: name.into(),
            triangles,
            transform,
            support_paint: Vec::new(),
            seam_paint: Vec::new(),
            fuzzy_paint: Vec::new(),
            color_paint: Vec::new(),
            brim_ears: Vec::new(),
            layer_profile: Vec::new(),
        }
    }
}

pub fn write_3mf(path: &Path, objects: &[MeshObject]) -> CoreResult<()> {
    if objects.is_empty() {
        return Err(CoreError::Message(
            "There is nothing on the plate to export.".into(),
        ));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| CoreError::write(path, error))?;
    }
    let model = build_model_xml(objects)?;
    let profile = layer_profile_text(objects);
    let file = File::create(path).map_err(|error| CoreError::write(path, error))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    write_entry(&mut zip, "[Content_Types].xml", CONTENT_TYPES, opts)?;
    write_entry(&mut zip, "_rels/.rels", RELS, opts)?;
    write_entry(&mut zip, "3D/3dmodel.model", &model, opts)?;
    if !profile.is_empty() {
        write_entry(
            &mut zip,
            "Metadata/Slic3r_PE_layer_heights_profile.txt",
            &profile,
            opts,
        )?;
    }
    let ears = brim_ear_text(objects);
    if !ears.is_empty() {
        write_entry(&mut zip, "Metadata/brim_ear_points.txt", &ears, opts)?;
    }
    zip.finish()
        .map_err(|error| CoreError::Message(format!("Could not finish the 3MF: {error}")))?;
    Ok(())
}

fn write_entry(
    zip: &mut zip::ZipWriter<File>,
    name: &str,
    contents: &str,
    opts: zip::write::SimpleFileOptions,
) -> CoreResult<()> {
    zip.start_file(name, opts)
        .map_err(|error| CoreError::Message(format!("Could not add {name} to the 3MF: {error}")))?;
    zip.write_all(contents.as_bytes()).map_err(|error| {
        CoreError::Message(format!("Could not write {name} into the 3MF: {error}"))
    })?;
    Ok(())
}

fn build_model_xml(objects: &[MeshObject]) -> CoreResult<String> {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:slic3rpe="http://schemas.slic3r.org/3mf/2017/06">
 <resources>
"#,
    );
    for (index, object) in objects.iter().enumerate() {
        let id = index + 1;
        xml.push_str(&format!(
            "  <object id=\"{id}\" type=\"model\" name=\"{}\">\n   <mesh>\n    <vertices>\n",
            escape(&object.name)
        ));
        let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
        let support: HashMap<u32, u8> = object.support_paint.iter().copied().collect();
        let seam: HashSet<u32> = object.seam_paint.iter().copied().collect();
        let fuzzy: HashSet<u32> = object.fuzzy_paint.iter().copied().collect();
        let color: HashMap<u32, u8> = object.color_paint.iter().copied().collect();
        let mut indices: Vec<[u32; 3]> = Vec::with_capacity(object.triangles.len());
        for triangle in &object.triangles {
            let mut tri = [0; 3];
            for (corner, vertex) in triangle.iter().enumerate() {
                let key = quantize(*vertex)?;
                let next = u32::try_from(map.len()).map_err(|_| {
                    CoreError::Message("The mesh has too many vertices for a 3MF.".into())
                })?;
                let id = *map.entry(key).or_insert(next);
                if id == next && map.len() == next as usize + 1 {
                    xml.push_str(&format!(
                        "     <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>\n",
                        fmt(vertex[0]),
                        fmt(vertex[1]),
                        fmt(vertex[2])
                    ));
                }
                tri[corner] = id;
            }
            indices.push(tri);
        }
        xml.push_str("    </vertices>\n    <triangles>\n");
        for (triangle_index, tri) in indices.iter().enumerate() {
            let index = u32::try_from(triangle_index).unwrap_or(u32::MAX);
            xml.push_str(&format!(
                "     <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"",
                tri[0], tri[1], tri[2]
            ));
            if let Some(state) = support.get(&index) {
                xml.push_str(&format!(
                    " slic3rpe:custom_supports=\"{}\"",
                    support_nibble(*state)
                ));
            }
            if seam.contains(&index) {
                xml.push_str(" slic3rpe:custom_seam=\"4\"");
            }
            if fuzzy.contains(&index) {
                xml.push_str(" slic3rpe:fuzzy_skin=\"4\"");
            }
            if let Some(state) = color.get(&index) {
                xml.push_str(&format!(
                    " slic3rpe:mmu_segmentation=\"{}\"",
                    facet_code(*state)
                ));
            }
            xml.push_str("/>\n");
        }
        xml.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    xml.push_str(" </resources>\n <build>\n");
    for (index, object) in objects.iter().enumerate() {
        xml.push_str(&format!(
            "  <item objectid=\"{}\" transform=\"{}\"/>\n",
            index + 1,
            object
                .transform
                .iter()
                .map(|n| fmt(*n))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    xml.push_str(" </build>\n</model>\n");
    Ok(xml)
}

/// OrcaSlicer `TriangleSelector::serialize` stores an unsplit facet as four bits:
/// split count 0, then the 2-bit state. State 1 (enforcer) is the hex digit `4`.
/// State 2 (blocker) is `8`.
/// Orca stores an unsplit facet as hex nibbles. States 0–2 are one digit
/// (`4` enforces or paints filament 1, `8` blocks or paints filament 2).
/// States 3–17 prepend that value minus 3 to the digit `C`.
fn facet_code(state: u8) -> String {
    if state <= 2 {
        return hex_digit(u32::from(state) << 2);
    }
    if state <= 17 {
        return format!("{}C", hex_digit(u32::from(state - 3)));
    }
    format!("{}FC", hex_digit(u32::from(state.saturating_sub(18))))
}

fn support_nibble(state: u8) -> String {
    facet_code(state)
}

fn hex_digit(nibble: u32) -> String {
    let nibble = nibble & 0xF;
    let ch = if nibble < 10 {
        char::from(b'0' + nibble as u8)
    } else {
        char::from(b'A' + nibble as u8 - 10)
    };
    ch.to_string()
}

fn brim_ear_text(objects: &[MeshObject]) -> String {
    let mut body = String::new();
    for (index, object) in objects.iter().enumerate() {
        if object.brim_ears.is_empty() {
            continue;
        }
        body.push_str(&format!("object_id={}|", index + 1));
        for (ear_index, ear) in object.brim_ears.iter().enumerate() {
            if ear_index > 0 {
                body.push(' ');
            }
            body.push_str(&format!(
                "{} {} {} {}",
                fmt(ear[0]),
                fmt(ear[1]),
                fmt(ear[2]),
                fmt(ear[3])
            ));
        }
        body.push('\n');
    }
    if body.is_empty() {
        String::new()
    } else {
        format!("brim_points_format_version=0\n{body}")
    }
}

fn layer_profile_text(objects: &[MeshObject]) -> String {
    let mut out = String::new();
    for (index, object) in objects.iter().enumerate() {
        if object.layer_profile.len() < 4 || !object.layer_profile.len().is_multiple_of(2) {
            continue;
        }
        out.push_str(&format!("object_id={}|", index + 1));
        for (pair, value) in object.layer_profile.iter().enumerate() {
            if pair > 0 {
                out.push(';');
            }
            out.push_str(&fmt(*value));
        }
        out.push('\n');
    }
    out
}

fn quantize(vertex: Vec3) -> CoreResult<(i64, i64, i64)> {
    Ok((quant(vertex[0])?, quant(vertex[1])?, quant(vertex[2])?))
}

fn quant(value: f64) -> CoreResult<i64> {
    if !value.is_finite() {
        return Err(CoreError::Message(
            "A mesh vertex is not a finite number.".into(),
        ));
    }
    let scaled = (value * 1000.0).round();
    if !(-9.0e15..=9.0e15).contains(&scaled) {
        return Err(CoreError::Message(
            "A mesh vertex is too large to export.".into(),
        ));
    }
    Ok(scaled as i64)
}

fn fmt(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>
"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;

#[derive(Debug, Clone)]
pub struct BakedMesh {
    pub name: String,
    pub triangles: Vec<[Vec3; 3]>,
}

pub fn read_zip_entry_ending_with(path: &Path, suffix: &str) -> CoreResult<String> {
    let file = File::open(path).map_err(|error| CoreError::read(path, error))?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|error| CoreError::Message(format!("Could not open archive: {error}")))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| {
            CoreError::Message(format!("Could not read an archive entry: {error}"))
        })?;
        let Some(name) = entry.enclosed_name().map(|path| path.to_path_buf()) else {
            return Err(CoreError::Message(
                "The archive contains an unsafe path.".into(),
            ));
        };
        let label = name.to_string_lossy().replace('\\', "/");
        if label.ends_with(suffix) {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut entry, &mut text)
                .map_err(|error| CoreError::read(path, error))?;
            return Ok(text);
        }
    }
    Err(CoreError::Message(format!(
        "The archive has no entry ending in '{suffix}'."
    )))
}

pub fn read_3mf_meshes(path: &Path) -> CoreResult<Vec<BakedMesh>> {
    let file = File::open(path).map_err(|error| CoreError::read(path, error))?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|error| CoreError::Message(format!("Could not open 3MF: {error}")))?;
    let mut model_xml = None;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| CoreError::Message(format!("Could not read a 3MF entry: {error}")))?;
        let Some(name) = entry.enclosed_name().map(|path| path.to_path_buf()) else {
            return Err(CoreError::Message(
                "The 3MF contains an unsafe path and was not imported.".into(),
            ));
        };
        if name.ends_with("3dmodel.model") {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut entry, &mut text)
                .map_err(|error| CoreError::read(path, error))?;
            model_xml = Some(text);
            break;
        }
    }
    let Some(xml) = model_xml else {
        return Err(CoreError::Message(
            "The 3MF has no 3D model to import.".into(),
        ));
    };
    parse_model_xml(&xml)
}

fn parse_model_xml(xml: &str) -> CoreResult<Vec<BakedMesh>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut objects: Vec<RawObject> = Vec::new();
    let mut current: Option<RawObject> = None;
    let mut builds: Vec<(u32, [f64; 12])> = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(event)) => {
                let name = local(event.name().as_ref());
                if name == "object" {
                    if event_has_component_child_marker(event.name().as_ref()) {
                        // Components are detected on their own tag.
                    }
                    current = Some(RawObject {
                        id: attr_u32(event.attributes(), "id")?,
                        name: attr_string(event.attributes(), "name").unwrap_or_default(),
                        vertices: Vec::new(),
                        triangles: Vec::new(),
                    });
                } else if name == "component" {
                    return Err(CoreError::Message(
                        "This 3MF uses component instances. Export it as a plain mesh and import that file.".into(),
                    ));
                }
            }
            Ok(Event::Empty(event)) => {
                let name = local(event.name().as_ref());
                if name == "vertex" {
                    let vertex = [
                        attr_f64(event.attributes(), "x")?,
                        attr_f64(event.attributes(), "y")?,
                        attr_f64(event.attributes(), "z")?,
                    ];
                    current
                        .as_mut()
                        .ok_or_else(|| {
                            CoreError::Message("A 3MF vertex is outside an object.".into())
                        })?
                        .vertices
                        .push(vertex);
                } else if name == "triangle" {
                    let tri = [
                        attr_u32(event.attributes(), "v1")? as usize,
                        attr_u32(event.attributes(), "v2")? as usize,
                        attr_u32(event.attributes(), "v3")? as usize,
                    ];
                    current
                        .as_mut()
                        .ok_or_else(|| {
                            CoreError::Message("A 3MF triangle is outside an object.".into())
                        })?
                        .triangles
                        .push(tri);
                } else if name == "item" {
                    let id = attr_u32(event.attributes(), "objectid")?;
                    let transform = match attr_string(event.attributes(), "transform") {
                        Some(text) => parse_transform(&text)?,
                        None => identity(),
                    };
                    builds.push((id, transform));
                } else if name == "component" {
                    return Err(CoreError::Message(
                        "This 3MF uses component instances. Export it as a plain mesh and import that file.".into(),
                    ));
                }
            }
            Ok(Event::End(event)) => {
                if local(event.name().as_ref()) == "object" {
                    if let Some(object) = current.take() {
                        objects.push(object);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => {
                return Err(CoreError::Message(format!(
                    "Could not read the 3MF model: {error}"
                )))
            }
            _ => {}
        }
        buf.clear();
    }
    if builds.is_empty() {
        builds = objects
            .iter()
            .map(|object| (object.id, identity()))
            .collect();
    }
    let mut baked = Vec::new();
    for (id, transform) in builds {
        let Some(object) = objects.iter().find(|object| object.id == id) else {
            return Err(CoreError::Message(format!(
                "The 3MF build references missing object {id}."
            )));
        };
        let mut triangles = Vec::with_capacity(object.triangles.len());
        for tri in &object.triangles {
            let mut corners = [[0.0; 3]; 3];
            for (index, vertex_index) in tri.iter().enumerate() {
                let Some(vertex) = object.vertices.get(*vertex_index) else {
                    return Err(CoreError::Message(
                        "The 3MF has a triangle that points past its vertices.".into(),
                    ));
                };
                corners[index] = apply_transform(transform, *vertex);
            }
            triangles.push(corners);
        }
        let name = if object.name.is_empty() {
            format!("Object {id}")
        } else {
            object.name.clone()
        };
        baked.push(BakedMesh { name, triangles });
    }
    if baked.is_empty() {
        return Err(CoreError::Message("The 3MF model is empty.".into()));
    }
    Ok(baked)
}

struct RawObject {
    id: u32,
    name: String,
    vertices: Vec<Vec3>,
    triangles: Vec<[usize; 3]>,
}

fn identity() -> [f64; 12] {
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]
}

fn apply_transform(m: [f64; 12], v: Vec3) -> Vec3 {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2] + m[9],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2] + m[10],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2] + m[11],
    ]
}

fn parse_transform(text: &str) -> CoreResult<[f64; 12]> {
    let numbers: Vec<f64> = text
        .split_whitespace()
        .map(|token| {
            token.parse::<f64>().map_err(|_| {
                CoreError::Message(format!("Could not read 3MF transform value '{token}'."))
            })
        })
        .collect::<CoreResult<Vec<_>>>()?;
    if numbers.len() != 12 || numbers.iter().any(|n| !n.is_finite()) {
        return Err(CoreError::Message(
            "A 3MF transform must be 12 finite numbers.".into(),
        ));
    }
    let mut out = [0.0; 12];
    out.copy_from_slice(&numbers);
    Ok(out)
}

fn local(name: &[u8]) -> String {
    let bytes = match name.iter().rposition(|byte| *byte == b'}') {
        Some(index) => &name[index + 1..],
        None => name,
    };
    String::from_utf8_lossy(bytes).into_owned()
}

fn event_has_component_child_marker(_name: &[u8]) -> bool {
    false
}

fn attr_string(
    attributes: quick_xml::events::attributes::Attributes<'_>,
    key: &str,
) -> Option<String> {
    for attr in attributes {
        let Ok(attr) = attr else { continue };
        if local(attr.key.as_ref()) == key {
            return attr.unescape_value().ok().map(|value| value.into_owned());
        }
    }
    None
}

fn attr_f64(
    attributes: quick_xml::events::attributes::Attributes<'_>,
    key: &str,
) -> CoreResult<f64> {
    let Some(text) = attr_string(attributes, key) else {
        return Err(CoreError::Message(format!(
            "A 3MF value is missing '{key}'."
        )));
    };
    text.parse::<f64>()
        .map_err(|_| CoreError::Message(format!("Could not read 3MF number '{text}'.")))
}

fn attr_u32(
    attributes: quick_xml::events::attributes::Attributes<'_>,
    key: &str,
) -> CoreResult<u32> {
    let Some(text) = attr_string(attributes, key) else {
        return Err(CoreError::Message(format!(
            "A 3MF value is missing '{key}'."
        )));
    };
    text.parse::<u32>()
        .map_err(|_| CoreError::Message(format!("Could not read 3MF index '{text}'.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::threemf_transform;
    use crate::stl::{cube_triangles, Mesh};

    #[test]
    fn roundtrip_applies_the_build_transform() {
        let dir = std::env::temp_dir().join(format!("myslicer-3mf-{}", std::process::id()));
        let path = dir.join("cube.3mf");
        let triangles = cube_triangles(10.0);
        let mesh = Mesh {
            triangles: triangles.clone(),
        };
        let center = mesh.bounds().unwrap().center();
        let transform =
            threemf_transform(center, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [15.0, 5.0, 5.0]);
        write_3mf(&path, &[MeshObject::plain("cube", triangles, transform)]).unwrap();
        let baked = read_3mf_meshes(&path).unwrap();
        assert_eq!(baked.len(), 1);
        assert_eq!(baked[0].triangles.len(), 12);
        let min_x = baked[0]
            .triangles
            .iter()
            .flatten()
            .map(|vertex| vertex[0])
            .fold(f64::INFINITY, f64::min);
        assert!((min_x - 10.0).abs() < 1e-3, "min x was {min_x}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn writes_orca_paint_and_layer_profile() {
        let dir = std::env::temp_dir().join(format!("myslicer-paint-{}", std::process::id()));
        let path = dir.join("painted.3mf");
        let mut object = MeshObject::plain(
            "cube",
            cube_triangles(10.0),
            [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
        );
        object.support_paint = vec![(0, 1), (1, 2)];
        object.seam_paint = vec![0];
        object.layer_profile = vec![0.0, 0.2, 10.0, 0.12];
        write_3mf(&path, &[object]).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&path).unwrap()).unwrap();
        let mut model = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("3D/3dmodel.model").unwrap(), &mut model)
            .unwrap();
        assert!(model.contains("slic3rpe:custom_supports=\"4\""));
        assert!(model.contains("slic3rpe:custom_supports=\"8\""));
        assert!(model.contains("slic3rpe:custom_seam=\"4\""));
        let mut profile = String::new();
        std::io::Read::read_to_string(
            &mut zip
                .by_name("Metadata/Slic3r_PE_layer_heights_profile.txt")
                .unwrap(),
            &mut profile,
        )
        .unwrap();
        assert!(profile.starts_with("object_id=1|"));
        assert!(profile.contains("0.12"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
