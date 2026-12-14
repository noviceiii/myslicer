use std::fs;
use std::path::{Path, PathBuf};

use myslicer_core::{
    export_orca_map, filament_orca_extras, parse_slice_info, printer_profile, read_stl,
    read_zip_entry_ending_with, threemf_transform, validate_project, write_3mf, Bounds, MeshObject,
    Project,
};
use serde_json::Value;

use crate::engine::{command_args, CommandRunner, SlicerError};

#[derive(Debug, Clone)]
pub struct SliceReport {
    pub output_path: PathBuf,
    pub argv: Vec<String>,
    pub prediction_seconds: Option<u64>,
    pub filament_grams: Option<f64>,
    pub log_tail: String,
    pub warning: Option<String>,
}

pub fn slice_project(
    project: &Project,
    work_dir: &Path,
    engine: &Path,
    printer_preset: Option<&Path>,
    runner: &impl CommandRunner,
) -> Result<SliceReport, SlicerError> {
    validate_project(project)?;
    if project.objects.is_empty() {
        return Err(SlicerError::Message(
            "Add a model to the plate before slicing.".into(),
        ));
    }
    if !engine.is_file() {
        return Err(SlicerError::Message(format!(
            "The slicer {} is not a file.",
            engine.display()
        )));
    }
    fs::create_dir_all(work_dir).map_err(|error| {
        SlicerError::Message(format!("Could not create {}: {error}", work_dir.display()))
    })?;

    let mut objects = Vec::new();
    for object in &project.objects {
        let mesh = read_stl(Path::new(&object.source_path))?;
        let raw = mesh.bounds()?;
        let center = Bounds {
            min: object.bounds_min,
            max: object.bounds_max,
        }
        .center();
        if (center[0] - raw.center()[0]).abs() > 0.2
            || (center[1] - raw.center()[1]).abs() > 0.2
            || (center[2] - raw.center()[2]).abs() > 0.2
        {
            return Err(SlicerError::Message(format!(
                "'{}' no longer matches its saved bounds. Import it again.",
                object.name
            )));
        }
        let triangle_count = u32::try_from(mesh.triangles.len()).unwrap_or(u32::MAX);
        for paint in &object.support_paint {
            if paint.triangle >= triangle_count {
                return Err(SlicerError::Message(format!(
                    "Support paint on '{}' points at triangle {}, but the mesh has {triangle_count}.",
                    object.name, paint.triangle
                )));
            }
        }
        for triangle in object.seam_paint.iter().chain(object.fuzzy_paint.iter()) {
            if *triangle >= triangle_count {
                return Err(SlicerError::Message(format!(
                    "Paint on '{}' points at triangle {triangle}, but the mesh has {triangle_count}.",
                    object.name
                )));
            }
        }
        for paint in &object.color_paint {
            if paint.triangle >= triangle_count {
                return Err(SlicerError::Message(format!(
                    "Color paint on '{}' points at triangle {}, but the mesh has {triangle_count}.",
                    object.name, paint.triangle
                )));
            }
        }
        let mut layer_profile = Vec::new();
        for band in &object.layer_bands {
            layer_profile.extend([band.z_low, band.height, band.z_high, band.height]);
        }
        objects.push(MeshObject {
            name: object.name.clone(),
            triangles: mesh.triangles,
            transform: threemf_transform(
                object.center,
                object.rotation_deg,
                object.scale,
                object.position,
            ),
            support_paint: object
                .support_paint
                .iter()
                .map(|paint| (paint.triangle, paint.state))
                .collect(),
            seam_paint: object.seam_paint.clone(),
            fuzzy_paint: object.fuzzy_paint.clone(),
            color_paint: object
                .color_paint
                .iter()
                .map(|paint| (paint.triangle, paint.state))
                .collect(),
            brim_ears: object
                .brim_ears
                .iter()
                .map(|ear| [ear.x, ear.y, ear.z, ear.radius])
                .collect(),
            layer_profile,
        });
    }
    let input = work_dir.join("input.3mf");
    write_3mf(&input, &objects)?;

    let catalog = myslicer_core::catalog()?;
    let process = export_orca_map(&catalog, "process", &project.process)?;
    let process_path = work_dir.join("process.json");
    write_json(&process_path, &Value::Object(process))?;

    let limits = match printer_profile(&project.printer_id) {
        Ok(profile) => (
            profile.name.to_string(),
            profile.bed_width_mm,
            profile.bed_depth_mm,
            profile.bed_height_mm,
            profile.nozzle_diameter_mm,
        ),
        Err(_) => (
            project.printer_id.clone(),
            project.plate.width,
            project.plate.depth,
            project.plate.height,
            0.4,
        ),
    };
    let (printer_path, warning) = if let Some(preset) = printer_preset {
        if !preset.is_file() {
            return Err(SlicerError::Message(format!(
                "The printer preset {} is missing.",
                preset.display()
            )));
        }
        (
            preset.to_path_buf(),
            Some(
                "Slicing with the selected OrcaSlicer printer preset. Plate size and start G-code come from that preset."
                    .to_string(),
            ),
        )
    } else {
        let path = work_dir.join("printer.json");
        write_json(
            &path,
            &myslicer_core::printer_limits_json(&limits.0, limits.1, limits.2, limits.3, limits.4),
        )?;
        (
            path,
            Some(format!(
                "No OrcaSlicer printer preset was selected. Machine limits are the {}×{}×{} mm plate; start G-code comes from OrcaSlicer's own defaults. Choose an exported preset in Settings when you have one.",
                limits.1, limits.2, limits.3
            )),
        )
    };

    let mut filament_paths = Vec::new();
    for (index, filament) in project.filaments.iter().enumerate() {
        let mut map = export_orca_map(&catalog, "filament", &filament.settings)?;
        for (key, value) in filament_orca_extras(&filament.material, &filament.color) {
            map.insert(key, value);
        }
        let path = work_dir.join(format!("filament-{index}.json"));
        write_json(&path, &Value::Object(map))?;
        filament_paths.push(path.display().to_string());
    }

    let output = work_dir.join("output.3mf");
    let settings = format!("{};{}", process_path.display(), printer_path.display());
    let args = command_args(&input, &settings, &filament_paths.join(";"), &output);
    let produced = runner.run(engine, &args)?;
    let log_tail = tail(&format!("{}{}", produced.stdout, produced.stderr));
    if produced.code != 0 {
        return Err(SlicerError::Message(format!(
            "OrcaSlicer exited with status {}.\n{log_tail}",
            produced.code
        )));
    }
    if !output.is_file() {
        return Err(SlicerError::Message(format!(
            "OrcaSlicer finished but did not write {}.\n{log_tail}",
            output.display()
        )));
    }
    let info_xml = read_zip_entry_ending_with(&output, "slice_info.config")?;
    let info = parse_slice_info(&info_xml)?;
    Ok(SliceReport {
        output_path: output,
        argv: args,
        prediction_seconds: info.prediction_seconds,
        filament_grams: info.filament_grams,
        log_tail,
        warning,
    })
}

fn write_json(path: &Path, value: &Value) -> Result<(), SlicerError> {
    let text = serde_json::to_vec_pretty(value)
        .map_err(|error| SlicerError::Message(format!("Could not encode settings: {error}")))?;
    fs::write(path, text).map_err(|error| {
        SlicerError::Message(format!("Could not write {}: {error}", path.display()))
    })
}

fn tail(text: &str) -> String {
    const MAX: usize = 8_000;
    if text.len() <= MAX {
        return text.to_string();
    }
    let mut start = text.len() - MAX;
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    format!("…{}", &text[start..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{RunOutput, SlicerError};
    use myslicer_core::{cube_triangles, write_stl, Project};

    struct FakeRunner {
        fail: bool,
    }

    impl CommandRunner for FakeRunner {
        fn run(&self, _program: &Path, args: &[String]) -> Result<RunOutput, SlicerError> {
            if self.fail {
                return Ok(RunOutput {
                    code: 1,
                    stdout: String::new(),
                    stderr: "bed collision".into(),
                });
            }
            let output = args
                .windows(2)
                .find(|pair| pair[0] == "--export-3mf")
                .map(|pair| PathBuf::from(&pair[1]))
                .unwrap();
            let info = work_info();
            let file = std::fs::File::create(&output).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file(
                "Metadata/slice_info.config",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            use std::io::Write;
            zip.write_all(info.as_bytes()).unwrap();
            zip.finish().unwrap();
            Ok(RunOutput {
                code: 0,
                stdout: "sliced".into(),
                stderr: String::new(),
            })
        }
    }

    fn work_info() -> String {
        r#"<config><plate><metadata key="prediction" value="90"/><metadata key="weight" value="3.25"/></plate></config>"#.into()
    }

    #[test]
    fn fake_engine_still_parses_a_real_slice_info() {
        let root = std::env::temp_dir().join(format!("myslicer-job-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let stl = root.join("cube.stl");
        write_stl(&stl, "cube", &cube_triangles(20.0)).unwrap();
        let mut project = Project::default_x2d().unwrap();
        project.objects.push(myslicer_core::ModelObject {
            id: "cube1".into(),
            name: "cube".into(),
            source_path: stl.display().to_string(),
            position: [128.0, 128.0, 10.0],
            rotation_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            center: [10.0, 10.0, 10.0],
            bounds_min: [0.0, 0.0, 0.0],
            bounds_max: [20.0, 20.0, 20.0],
            filament_index: 0,
            plate_id: "plate-1".into(),
            support_paint: Vec::new(),
            seam_paint: Vec::new(),
            fuzzy_paint: Vec::new(),
            color_paint: Vec::new(),
            brim_ears: Vec::new(),
            layer_bands: Vec::new(),
        });
        let engine = root.join("orca-slicer");
        std::fs::write(&engine, b"not really executed").unwrap();
        let report = slice_project(
            &project,
            &root.join("work"),
            &engine,
            None,
            &FakeRunner { fail: false },
        )
        .unwrap();
        assert_eq!(report.prediction_seconds, Some(90));
        assert_eq!(report.filament_grams, Some(3.25));
        assert!(report.warning.unwrap().contains("start G-code"));
        let error = slice_project(
            &project,
            &root.join("work2"),
            &engine,
            None,
            &FakeRunner { fail: true },
        )
        .unwrap_err();
        assert!(error.to_string().contains("bed collision"));
        let _ = std::fs::remove_dir_all(root);
    }
}
