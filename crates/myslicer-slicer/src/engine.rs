use std::path::{Path, PathBuf};
use std::process::Command;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SlicerError {
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Core(#[from] myslicer_core::CoreError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineSource {
    Bundled,
    Setting,
    Install,
    Path,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedEngine {
    pub path: PathBuf,
    pub source: EngineSource,
}

pub fn command_args(input: &Path, settings: &str, filaments: &str, output: &Path) -> Vec<String> {
    vec![
        input.display().to_string(),
        "--load-settings".into(),
        settings.to_string(),
        "--load-filaments".into(),
        filaments.to_string(),
        "--slice".into(),
        "0".into(),
        "--export-3mf".into(),
        output.display().to_string(),
    ]
}

/// Bundled copies of the OrcaSlicer 2.5.3 engine that ship inside the app.
pub fn bundled_engine_candidates(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for dir in dirs {
        paths.push(dir.join("engine/OrcaSlicer.app/Contents/MacOS/OrcaSlicer"));
        paths.push(dir.join("engine/orca-slicer.exe"));
        paths.push(dir.join("engine/orca-slicer"));
        paths.push(dir.join("OrcaSlicer.app/Contents/MacOS/OrcaSlicer"));
    }
    paths
}

/// `explicit` is the path from Settings. If it is set and missing, this fails
/// instead of quietly using another binary. `bundled` is searched before any
/// copy the developer installed on the machine.
pub fn resolve_engine(
    explicit: Option<&Path>,
    bundled: &[PathBuf],
) -> Result<ResolvedEngine, SlicerError> {
    if let Some(path) = explicit {
        if path.is_file() {
            return Ok(ResolvedEngine {
                path: path.to_path_buf(),
                source: EngineSource::Setting,
            });
        }
        return Err(SlicerError::Message(format!(
            "The slicer path {} does not point to a file. Build the bundled engine with npm run build:engine, or pick the executable in Settings.",
            path.display()
        )));
    }
    for candidate in bundled {
        if candidate.is_file() {
            return Ok(ResolvedEngine {
                path: candidate.clone(),
                source: EngineSource::Bundled,
            });
        }
    }
    for candidate in default_install_candidates() {
        if candidate.is_file() {
            return Ok(ResolvedEngine {
                path: candidate,
                source: EngineSource::Install,
            });
        }
    }
    if let Some(path_env) = std::env::var_os("PATH") {
        if let Some(found) = search_path(&path_env.to_string_lossy(), &binary_names()) {
            return Ok(ResolvedEngine {
                path: found,
                source: EngineSource::Path,
            });
        }
    }
    Err(SlicerError::Message(
        "The bundled OrcaSlicer 2.5.3 engine is not in this app build. On a developer machine, run npm run build:engine, then npm run dev again. MySlicer does not download a separate slicer."
            .into(),
    ))
}

pub fn search_path(path_env: &str, names: &[&str]) -> Option<PathBuf> {
    for dir in std::env::split_paths(path_env) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn binary_names() -> Vec<&'static str> {
    vec![
        "orca-slicer",
        "OrcaSlicer",
        "orca-slicer.exe",
        "OrcaSlicer.exe",
    ]
}

pub fn default_install_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    #[cfg(target_os = "macos")]
    {
        paths.push(PathBuf::from(
            "/Applications/OrcaSlicer.app/Contents/MacOS/OrcaSlicer",
        ));
        if let Some(home) = std::env::var_os("HOME") {
            paths.push(
                PathBuf::from(home).join("Applications/OrcaSlicer.app/Contents/MacOS/OrcaSlicer"),
            );
        }
    }
    #[cfg(target_os = "windows")]
    {
        paths.push(PathBuf::from(
            r"C:\Program Files\OrcaSlicer\orca-slicer.exe",
        ));
        paths.push(PathBuf::from(r"C:\Program Files\OrcaSlicer\OrcaSlicer.exe"));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            paths.push(PathBuf::from(local).join(r"Programs\OrcaSlicer\orca-slicer.exe"));
        }
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        paths.push(PathBuf::from("/usr/bin/orca-slicer"));
        paths.push(PathBuf::from("/usr/local/bin/orca-slicer"));
    }
    paths
}

pub fn find_named_presets(roots: &[PathBuf], needle: &str) -> PresetSearch {
    let mut presets = Vec::new();
    let mut unreadable = Vec::new();
    for root in roots {
        if !root.exists() {
            continue;
        }
        walk(root, needle, 0, &mut presets, &mut unreadable);
    }
    presets.sort();
    PresetSearch {
        presets,
        unreadable,
    }
}

#[derive(Debug, Default)]
pub struct PresetSearch {
    pub presets: Vec<PathBuf>,
    pub unreadable: Vec<String>,
}

fn walk(
    dir: &Path,
    needle: &str,
    depth: usize,
    presets: &mut Vec<PathBuf>,
    unreadable: &mut Vec<String>,
) {
    if depth > 6 || presets.len() >= 50 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            unreadable.push(format!("{} ({error})", dir.display()));
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, needle, depth + 1, presets, unreadable);
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".json") && name.contains(needle))
        {
            presets.push(path);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub trait CommandRunner {
    fn run(&self, program: &Path, args: &[String]) -> Result<RunOutput, SlicerError>;
}

pub struct SystemRunner;

impl CommandRunner for SystemRunner {
    fn run(&self, program: &Path, args: &[String]) -> Result<RunOutput, SlicerError> {
        let output = Command::new(program).args(args).output().map_err(|error| {
            SlicerError::Message(format!(
                "Could not start {}: {error}. Install OrcaSlicer or choose its executable in Settings.",
                program.display()
            ))
        })?;
        Ok(RunOutput {
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_command_matches_the_orca_cli() {
        let args = command_args(
            Path::new("in.3mf"),
            "process.json;printer.json",
            "pla.json",
            Path::new("out.3mf"),
        );
        assert_eq!(args[0], "in.3mf");
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--slice" && pair[1] == "0"));
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--export-3mf" && pair[1] == "out.3mf"));
        assert!(args.iter().any(|arg| arg == "process.json;printer.json"));
    }

    #[test]
    fn a_missing_explicit_path_is_an_error() {
        let missing = std::env::temp_dir().join("myslicer-no-such-orca");
        let error = resolve_engine(Some(&missing), &[]).unwrap_err();
        assert!(error.to_string().contains("does not point to a file"));
    }

    #[test]
    fn path_search_finds_a_file_in_a_directory() {
        let dir = std::env::temp_dir().join(format!("myslicer-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("orca-slicer");
        std::fs::write(&bin, b"#!/bin/sh\n").unwrap();
        let found = search_path(&dir.display().to_string(), &["orca-slicer"]).unwrap();
        assert_eq!(found, bin);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bundled_engine_wins_over_a_path_install() {
        let dir = std::env::temp_dir().join(format!("myslicer-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bundled = dir.join("engine/orca-slicer");
        std::fs::create_dir_all(bundled.parent().unwrap()).unwrap();
        std::fs::write(&bundled, b"engine").unwrap();
        let resolved = resolve_engine(None, std::slice::from_ref(&bundled)).unwrap();
        assert_eq!(resolved.source, EngineSource::Bundled);
        assert_eq!(resolved.path, bundled);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn preset_search_matches_the_file_name_only() {
        let dir = std::env::temp_dir().join(format!("myslicer-preset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("machine")).unwrap();
        std::fs::write(
            dir.join("machine").join("Bambu Lab X2D 0.4 nozzle.json"),
            b"{}",
        )
        .unwrap();
        std::fs::write(dir.join("machine").join("other.json"), b"{}").unwrap();
        let found = find_named_presets(std::slice::from_ref(&dir), "X2D");
        assert_eq!(found.presets.len(), 1);
        assert!(found.unreadable.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
