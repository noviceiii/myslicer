use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::error::{CoreError, CoreResult};
use crate::model::{validate_project, Project};

/// A directory holding `project.json` and `models/` while the user is editing.
#[derive(Debug, Clone)]
pub struct SessionDir {
    pub root: PathBuf,
}

impl SessionDir {
    pub fn create(root: impl Into<PathBuf>) -> CoreResult<Self> {
        let root = root.into();
        fs::create_dir_all(root.join("models")).map_err(|error| CoreError::write(&root, error))?;
        Ok(Self { root })
    }

    pub fn model_path(&self, id: &str, extension: &str) -> CoreResult<PathBuf> {
        safe_id(id)?;
        Ok(self.root.join("models").join(format!("{id}.{extension}")))
    }
}

pub fn pack_project(project: &Project, destination: &Path) -> CoreResult<()> {
    validate_project(project)?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| CoreError::write(destination, error))?;
    }
    let mut archived = project.clone();
    for object in &mut archived.objects {
        let file_name = format!("{}.stl", safe_id(&object.id)?);
        object.source_path = format!("models/{file_name}");
    }
    let json = serde_json::to_vec_pretty(&archived)
        .map_err(|error| CoreError::Message(format!("Could not encode the project: {error}")))?;
    let file = File::create(destination).map_err(|error| CoreError::write(destination, error))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("project.json", opts)
        .map_err(|error| CoreError::Message(format!("Could not start project.json: {error}")))?;
    zip.write_all(&json)
        .map_err(|error| CoreError::write(destination, error))?;
    for (object, archived_object) in project.objects.iter().zip(&archived.objects) {
        let bytes = fs::read(&object.source_path).map_err(|error| {
            CoreError::Message(format!(
                "Cannot save '{}' because {} could not be read: {error}",
                object.name, object.source_path
            ))
        })?;
        zip.start_file(&archived_object.source_path, opts)
            .map_err(|error| CoreError::Message(format!("Could not store a model: {error}")))?;
        zip.write_all(&bytes)
            .map_err(|error| CoreError::write(destination, error))?;
    }
    zip.finish().map_err(|error| {
        CoreError::Message(format!("Could not finish the project file: {error}"))
    })?;
    Ok(())
}

pub fn unpack_project(archive: &Path, destination: &Path) -> CoreResult<Project> {
    fs::create_dir_all(destination.join("models"))
        .map_err(|error| CoreError::write(destination, error))?;
    let file = File::open(archive).map_err(|error| CoreError::read(archive, error))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|error| CoreError::Message(format!("Could not open the project: {error}")))?;
    let mut project_json = None;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|error| {
            CoreError::Message(format!("Could not read a project entry: {error}"))
        })?;
        let Some(safe) = entry.enclosed_name().map(|path| path.to_path_buf()) else {
            return Err(CoreError::Message(
                "The project file contains an unsafe path and was not opened.".into(),
            ));
        };
        let name = safe.to_string_lossy().replace('\\', "/");
        if name == "project.json" {
            let mut text = String::new();
            entry
                .read_to_string(&mut text)
                .map_err(|error| CoreError::read(archive, error))?;
            project_json = Some(text);
            continue;
        }
        if !(name.starts_with("models/") && !name.ends_with('/')) {
            return Err(CoreError::Message(format!(
                "The project file contains an unexpected entry '{name}'."
            )));
        }
        let target = destination.join(&safe);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| CoreError::write(parent, error))?;
        }
        let mut out = File::create(&target).map_err(|error| CoreError::write(&target, error))?;
        std::io::copy(&mut entry, &mut out).map_err(|error| CoreError::write(&target, error))?;
    }
    let Some(json) = project_json else {
        return Err(CoreError::Message(
            "The project file has no project.json.".into(),
        ));
    };
    let mut project: Project = serde_json::from_str(&json)
        .map_err(|error| CoreError::Message(format!("The project file is not valid: {error}")))?;
    for object in &mut project.objects {
        let relative = Path::new(&object.source_path);
        if relative.is_absolute()
            || relative
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(CoreError::Message(format!(
                "'{}' points outside the project file.",
                object.name
            )));
        }
        object.source_path = destination.join(relative).display().to_string();
    }
    validate_project(&project)?;
    Ok(project)
}

fn safe_id(id: &str) -> CoreResult<&str> {
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(CoreError::Message(format!(
            "Model id '{id}' cannot be used in a file name."
        )));
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stl::{cube_triangles, write_stl};

    #[test]
    fn project_package_roundtrip() {
        let root = std::env::temp_dir().join(format!("myslicer-pkg-{}", uuid_suffix()));
        let session = SessionDir::create(&root).unwrap();
        let mut project = Project::default_x2d().unwrap();
        let stl = session.model_path("cube1", "stl").unwrap();
        write_stl(&stl, "cube", &cube_triangles(20.0)).unwrap();
        project.objects.push(crate::model::ModelObject {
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
        let packed = root.join("demo.myslicer");
        pack_project(&project, &packed).unwrap();
        let opened = root.join("opened");
        let loaded = unpack_project(&packed, &opened).unwrap();
        assert_eq!(loaded.name, "Untitled");
        assert!(loaded.objects[0].source_path.contains("cube1.stl"));
        assert!(Path::new(&loaded.objects[0].source_path).is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_zip_slip() {
        let root = std::env::temp_dir().join(format!("myslicer-slip-{}", uuid_suffix()));
        fs::create_dir_all(&root).unwrap();
        let archive_path = root.join("bad.myslicer");
        let file = File::create(&archive_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("../escape.txt", opts).unwrap();
        zip.write_all(b"nope").unwrap();
        zip.finish().unwrap();
        let error = unpack_project(&archive_path, &root.join("out")).unwrap_err();
        assert!(
            error.to_string().contains("unsafe")
                || error.to_string().contains("unexpected")
                || error.to_string().contains("project.json")
        );
        let _ = fs::remove_dir_all(root);
    }

    fn uuid_suffix() -> u32 {
        std::process::id()
    }
}
