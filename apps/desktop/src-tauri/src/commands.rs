use std::path::{Path, PathBuf};

use base64::Engine;
use myslicer_bambu::{
    capture_snapshot, devices, login_code, login_password, login_tfa, mjpeg_ffmpeg_args,
    prepare_project_file, rtsps_url, upload_ftps, BambuConnector, LanClient, LoginOutcome,
    MjpegProxy, PrinterConnector, PrinterSession, Region, UreqHttp,
};
use myslicer_core::{
    arrange, bake_mesh, calibration_mesh, cube_triangles, cut_at_z, emboss_text, lay_flat_rotation,
    load_profile_library, mesh_boolean, mesh_volume, new_id, pack_project, parse_boolean_op,
    parse_layer, read_3mf_meshes, read_stl, read_zip_entry_ending_with, seat_on_bed,
    unpack_project, write_preview_mesh, write_stl, ArrangeItem, Mesh, ModelObject, Project,
};
use myslicer_slicer::{
    bundled_engine_candidates, resolve_engine, slice_project, EngineSource, SystemRunner,
};
use serde::Serialize;
use tauri::{Manager, State};

use crate::state::{
    save_config, secret_get, secret_set, AmsLayout, AppState, SavedPrinter, SecretStore, Spool,
};

fn lock_data(state: &AppState) -> Result<std::sync::MutexGuard<'_, crate::state::Data>, String> {
    state
        .data
        .lock()
        .map_err(|_| "MySlicer could not lock its settings.".to_string())
}

fn lock_printer(state: &AppState) -> Result<std::sync::MutexGuard<'_, Option<LanClient>>, String> {
    state
        .printer
        .lock()
        .map_err(|_| "MySlicer could not lock the printer connection.".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Startup {
    pub project: Project,
    pub warnings: Vec<String>,
    pub secret_backend: String,
    pub config: crate::state::AppConfig,
    pub version: String,
}

#[tauri::command]
pub fn startup(state: State<'_, AppState>) -> Result<Startup, String> {
    let data = lock_data(&state)?;
    Ok(Startup {
        project: crate::state::fresh_project()?,
        warnings: data.warnings.clone(),
        secret_backend: match data.secrets {
            SecretStore::Keyring => "keychain".into(),
            SecretStore::File => "file".into(),
        },
        config: data.config.clone(),
        version: env!("CARGO_PKG_VERSION").into(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub found: bool,
    pub path: Option<String>,
    pub source: Option<String>,
    pub message: String,
    pub preset: Option<String>,
}

fn bundled_dirs(app: &tauri::AppHandle) -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(resource) = app.path().resource_dir() {
        dirs.push(resource);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
            dirs.push(parent.join("../Resources"));
        }
    }
    dirs.push(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    dirs
}

#[tauri::command]
pub fn engine_status(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<EngineStatus, String> {
    let data = lock_data(&state)?;
    let explicit = data.config.engine_path.as_deref().map(Path::new);
    let bundled = bundled_engine_candidates(&bundled_dirs(&app));
    match resolve_engine(explicit, &bundled) {
        Ok(resolved) => Ok(EngineStatus {
            found: true,
            path: Some(resolved.path.display().to_string()),
            source: Some(
                match resolved.source {
                    EngineSource::Bundled => "bundled",
                    EngineSource::Setting => "setting",
                    EngineSource::Install => "install",
                    EngineSource::Path => "path",
                }
                .into(),
            ),
            message: format!("Using OrcaSlicer at {}.", resolved.path.display()),
            preset: data.config.printer_preset.clone(),
        }),
        Err(error) => Ok(EngineStatus {
            found: false,
            path: data.config.engine_path.clone(),
            source: None,
            message: error.to_string(),
            preset: data.config.printer_preset.clone(),
        }),
    }
}

#[tauri::command]
pub fn set_engine_path(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<EngineStatus, String> {
    {
        let mut data = lock_data(&state)?;
        data.config.engine_path = path.filter(|value| !value.trim().is_empty());
        save_config(&data)?;
    }
    engine_status(app, state)
}

#[tauri::command]
pub fn set_printer_preset(state: State<'_, AppState>, path: Option<String>) -> Result<(), String> {
    let mut data = lock_data(&state)?;
    data.config.printer_preset = path.filter(|value| !value.trim().is_empty());
    save_config(&data)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetHit {
    pub path: String,
    pub unreadable: Vec<String>,
}

#[tauri::command]
pub fn find_presets(roots: Vec<String>) -> PresetHit {
    let paths: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).collect();
    let found = myslicer_slicer::find_named_presets(&paths, "X2D");
    PresetHit {
        path: found
            .presets
            .first()
            .map(|path| path.display().to_string())
            .unwrap_or_default(),
        unreadable: found.unreadable,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedModel {
    pub object: ModelObject,
    pub preview_path: String,
}

#[tauri::command]
pub fn import_model(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<ImportedModel>, String> {
    let source = PathBuf::from(&path);
    if !source.is_file() {
        return Err(format!("{path} is not a file."));
    }
    let extension = source
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let data = lock_data(&state)?;
    match extension.as_str() {
        "stl" => {
            let mesh = read_stl(&source).map_err(|error| error.to_string())?;
            let name = source
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("model")
                .to_string();
            Ok(vec![store_mesh(&data.session, &name, &mesh.triangles)?])
        }
        "3mf" => {
            let meshes = read_3mf_meshes(&source).map_err(|error| error.to_string())?;
            let mut imported = Vec::new();
            for mesh in meshes {
                imported.push(store_mesh(&data.session, &mesh.name, &mesh.triangles)?);
            }
            Ok(imported)
        }
        "step" | "stp" => Err(
            "STEP files are tessellated in the MySlicer window with OpenCascade. Import the file from File → Import."
                .into(),
        ),
        other => Err(format!(
            "MySlicer imports STL, 3MF, and STEP. '{other}' is not one of those."
        )),
    }
}

#[tauri::command]
pub fn insert_cube(state: State<'_, AppState>) -> Result<ImportedModel, String> {
    let data = lock_data(&state)?;
    store_mesh(&data.session, "Cube", &cube_triangles(20.0))
}

#[tauri::command]
pub fn import_triangles(
    state: State<'_, AppState>,
    name: String,
    vertices: Vec<f32>,
) -> Result<ImportedModel, String> {
    if !vertices.len().is_multiple_of(9) || vertices.is_empty() {
        return Err("The STEP mesh did not contain complete triangles.".into());
    }
    if vertices.len() / 3 > 1_500_000 {
        return Err(format!(
            "This STEP file tessellated to {} vertices, above the 1,500,000 vertex limit. Export a coarser STL instead.",
            vertices.len() / 3
        ));
    }
    let mut triangles = Vec::with_capacity(vertices.len() / 9);
    let (chunks, _) = vertices.as_chunks::<9>();
    for chunk in chunks {
        triangles.push([
            [
                f64::from(chunk[0]),
                f64::from(chunk[1]),
                f64::from(chunk[2]),
            ],
            [
                f64::from(chunk[3]),
                f64::from(chunk[4]),
                f64::from(chunk[5]),
            ],
            [
                f64::from(chunk[6]),
                f64::from(chunk[7]),
                f64::from(chunk[8]),
            ],
        ]);
    }
    let data = lock_data(&state)?;
    store_mesh(&data.session, &name, &triangles)
}

fn store_mesh(
    session: &Path,
    name: &str,
    triangles: &[[[f64; 3]; 3]],
) -> Result<ImportedModel, String> {
    let mesh = Mesh {
        triangles: triangles.to_vec(),
    };
    let bounds = mesh.bounds().map_err(|error| error.to_string())?;
    let center = bounds.center();
    let id = new_id();
    let stl_path = session.join("models").join(format!("{id}.stl"));
    let preview_path = session.join("models").join(format!("{id}.mesh"));
    write_stl(&stl_path, name, triangles).map_err(|error| error.to_string())?;
    write_preview_mesh(&preview_path, triangles).map_err(|error| error.to_string())?;
    let profile =
        myslicer_core::printer_profile(myslicer_core::X2D_ID).map_err(|error| error.to_string())?;
    let mut position = [
        profile.bed_width_mm / 2.0,
        profile.bed_depth_mm / 2.0,
        center[2],
    ];
    position = seat_on_bed(bounds, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], position)
        .map_err(|error| error.to_string())?;
    Ok(ImportedModel {
        object: ModelObject {
            id,
            name: name.to_string(),
            source_path: stl_path.display().to_string(),
            position,
            rotation_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            center,
            bounds_min: bounds.min,
            bounds_max: bounds.max,
            filament_index: 0,
            plate_id: "plate-1".into(),
            support_paint: Vec::new(),
            seam_paint: Vec::new(),
            fuzzy_paint: Vec::new(),
            color_paint: Vec::new(),
            brim_ears: Vec::new(),
            layer_bands: Vec::new(),
        },
        preview_path: preview_path.display().to_string(),
    })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrangeRequest {
    pub id: String,
    pub width: f64,
    pub depth: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrangePlacement {
    pub id: String,
    pub center_x: f64,
    pub center_y: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrangeResponse {
    pub placed: Vec<ArrangePlacement>,
    pub unplaced: Vec<String>,
}

#[tauri::command]
pub fn arrange_on_plate(items: Vec<ArrangeRequest>, gap: f64) -> Result<ArrangeResponse, String> {
    let profile =
        myslicer_core::printer_profile(myslicer_core::X2D_ID).map_err(|error| error.to_string())?;
    let input: Vec<ArrangeItem> = items
        .into_iter()
        .map(|item| ArrangeItem {
            id: item.id,
            width: item.width,
            depth: item.depth,
        })
        .collect();
    let result = arrange(&input, profile.bed_width_mm, profile.bed_depth_mm, gap)
        .map_err(|error| error.to_string())?;
    Ok(ArrangeResponse {
        placed: result
            .placed
            .into_iter()
            .map(|item| ArrangePlacement {
                id: item.id,
                center_x: item.center_x,
                center_y: item.center_y,
            })
            .collect(),
        unplaced: result.unplaced,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pose {
    pub rotation_deg: [f64; 3],
    pub position: [f64; 3],
}

#[tauri::command]
pub fn lay_flat(path: String, scale: [f64; 3], position: [f64; 3]) -> Result<Pose, String> {
    let mesh = read_stl(Path::new(&path)).map_err(|error| error.to_string())?;
    let rotation = lay_flat_rotation(&mesh).map_err(|error| error.to_string())?;
    let bounds = mesh.bounds().map_err(|error| error.to_string())?;
    let seated =
        seat_on_bed(bounds, rotation, scale, position).map_err(|error| error.to_string())?;
    Ok(Pose {
        rotation_deg: rotation,
        position: seated,
    })
}

#[tauri::command]
pub fn seat(
    path: String,
    rotation_deg: [f64; 3],
    scale: [f64; 3],
    position: [f64; 3],
) -> Result<[f64; 3], String> {
    let mesh = read_stl(Path::new(&path)).map_err(|error| error.to_string())?;
    let bounds = mesh.bounds().map_err(|error| error.to_string())?;
    seat_on_bed(bounds, rotation_deg, scale, position).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_project(project: Project, destination: String) -> Result<(), String> {
    pack_project(&project, Path::new(&destination)).map_err(|error| error.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedProject {
    pub project: Project,
    pub previews: Vec<ImportedModel>,
}

#[tauri::command]
pub fn open_project(state: State<'_, AppState>, path: String) -> Result<OpenedProject, String> {
    let data = lock_data(&state)?;
    let destination = data.session.join("opened");
    let project =
        unpack_project(Path::new(&path), &destination).map_err(|error| error.to_string())?;
    let mut previews = Vec::new();
    for object in &project.objects {
        let mesh = read_stl(Path::new(&object.source_path)).map_err(|error| error.to_string())?;
        let preview_path = data
            .session
            .join("models")
            .join(format!("{}.mesh", object.id));
        write_preview_mesh(&preview_path, &mesh.triangles).map_err(|error| error.to_string())?;
        previews.push(ImportedModel {
            object: object.clone(),
            preview_path: preview_path.display().to_string(),
        });
    }
    Ok(OpenedProject { project, previews })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SliceReportDto {
    pub output_path: String,
    pub prediction_seconds: Option<u64>,
    pub filament_grams: Option<f64>,
    pub log_tail: String,
    pub warning: Option<String>,
}

#[tauri::command]
pub fn slice(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: Project,
    plate_id: Option<String>,
) -> Result<SliceReportDto, String> {
    let data = lock_data(&state)?;
    let explicit = data.config.engine_path.as_deref().map(Path::new);
    let bundled = bundled_engine_candidates(&bundled_dirs(&app));
    let engine = resolve_engine(explicit, &bundled).map_err(|error| error.to_string())?;
    let plate_id = plate_id.unwrap_or_else(|| "plate-1".into());
    let mut project = project;
    project.objects.retain(|object| object.plate_id == plate_id);
    if project.objects.is_empty() {
        return Err(format!("Plate {plate_id} has no models to slice."));
    }
    let preset = data.config.printer_preset.as_deref().map(Path::new);
    let work = data.session.join("slice");
    let report = slice_project(&project, &work, &engine.path, preset, &SystemRunner)
        .map_err(|error| error.to_string())?;
    Ok(SliceReportDto {
        output_path: report.output_path.display().to_string(),
        prediction_seconds: report.prediction_seconds,
        filament_grams: report.filament_grams,
        log_tail: report.log_tail,
        warning: report.warning,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentDto {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub travel: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerDto {
    pub layer_index: u32,
    pub layer_count: u32,
    pub z: f64,
    pub segments: Vec<SegmentDto>,
    pub truncated: bool,
}

#[tauri::command]
pub fn preview_layer(path: String, layer: u32) -> Result<LayerDto, String> {
    let file = PathBuf::from(&path);
    let gcode = if path.ends_with(".gcode") {
        std::fs::read_to_string(&file).map_err(|error| format!("Could not read {path}: {error}"))?
    } else {
        read_zip_entry_ending_with(&file, "plate_1.gcode").map_err(|error| error.to_string())?
    };
    let preview = parse_layer(&gcode, layer).map_err(|error| error.to_string())?;
    Ok(LayerDto {
        layer_index: preview.layer_index,
        layer_count: preview.layer_count,
        z: preview.z,
        truncated: preview.truncated,
        segments: preview
            .segments
            .into_iter()
            .map(|segment| SegmentDto {
                x1: segment.x1,
                y1: segment.y1,
                x2: segment.x2,
                y2: segment.y2,
                travel: segment.travel,
            })
            .collect(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryDto {
    pub printers: Vec<DiscoveryPrinter>,
    pub rejected: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryPrinter {
    pub serial: String,
    pub host: String,
    pub model: String,
    pub name: String,
    pub connect: String,
    pub firmware: String,
}

#[tauri::command]
pub fn connector_capabilities() -> myslicer_bambu::PrinterCapabilities {
    BambuConnector.capabilities()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryMachineDto {
    pub id: String,
    pub vendor: String,
    pub name: String,
    pub bed_width_mm: f64,
    pub bed_depth_mm: f64,
    pub bed_height_mm: f64,
    pub filament_count: u32,
    pub process_count: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDto {
    pub machines: Vec<LibraryMachineDto>,
    pub errors: Vec<String>,
}

fn profile_library_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    roots.push(manifest.join("../../../third_party/OrcaSlicer/resources/profiles"));
    roots.push(PathBuf::from("third_party/OrcaSlicer/resources/profiles"));
    roots
}

#[tauri::command]
pub fn list_library_machines() -> Result<LibraryDto, String> {
    let root = profile_library_roots()
        .into_iter()
        .find(|path| path.is_dir())
        .ok_or_else(|| {
            "The OrcaSlicer profile library was not found. Build the engine, or check out the third_party/OrcaSlicer submodule.".to_string()
        })?;
    let library = load_profile_library(&root).map_err(|error| error.to_string())?;
    Ok(LibraryDto {
        errors: library.errors,
        machines: library
            .machines
            .into_iter()
            .map(|machine| LibraryMachineDto {
                id: machine.id,
                vendor: machine.vendor,
                name: machine.name,
                bed_width_mm: machine.bed_width_mm,
                bed_depth_mm: machine.bed_depth_mm,
                bed_height_mm: machine.bed_height_mm,
                filament_count: machine.filament_count,
                process_count: machine.process_count,
            })
            .collect(),
    })
}

#[tauri::command]
pub fn discover_printers(timeout_ms: u64) -> Result<DiscoveryDto, String> {
    let found = BambuConnector
        .discover(std::time::Duration::from_millis(timeout_ms))
        .map_err(|error| error.to_string())?;
    Ok(DiscoveryDto {
        rejected: found.rejected,
        printers: found
            .printers
            .into_iter()
            .map(|printer| DiscoveryPrinter {
                serial: printer.serial,
                host: printer.host,
                model: printer.model,
                name: printer.name,
                connect: printer.connect,
                firmware: printer.firmware,
            })
            .collect(),
    })
}

#[tauri::command]
pub fn save_printer(
    state: State<'_, AppState>,
    name: String,
    host: String,
    serial: String,
    model: String,
    access_code: String,
    connection: String,
) -> Result<SavedPrinter, String> {
    if name.trim().is_empty() || host.trim().is_empty() || serial.trim().is_empty() {
        return Err("A printer needs a name, an address, and a serial.".into());
    }
    let mut data = lock_data(&state)?;
    let serial = serial.trim().to_string();
    if access_code.trim().is_empty() && secret_get(&data, &format!("access:{serial}"))?.is_none() {
        return Err("Enter the access code from the printer's network screen.".into());
    }
    if !access_code.trim().is_empty() {
        secret_set(&data, &format!("access:{serial}"), access_code.trim())?;
    }
    let printer = SavedPrinter {
        id: new_id(),
        name: name.trim().to_string(),
        host: host.trim().to_string(),
        serial: serial.clone(),
        model,
        connection,
    };
    data.config
        .printers
        .retain(|existing| existing.serial != serial);
    data.config.printers.push(printer.clone());
    save_config(&data)?;
    Ok(printer)
}

#[tauri::command]
pub fn forget_printer(state: State<'_, AppState>, serial: String) -> Result<(), String> {
    let mut data = lock_data(&state)?;
    data.config
        .printers
        .retain(|printer| printer.serial != serial);
    save_config(&data)
}

#[tauri::command]
pub fn connect_printer(state: State<'_, AppState>, serial: String) -> Result<(), String> {
    let (host, code, cloud) = {
        let data = lock_data(&state)?;
        let printer = data
            .config
            .printers
            .iter()
            .find(|printer| printer.serial == serial)
            .ok_or_else(|| format!("No saved printer has serial {serial}."))?;
        let code = secret_get(&data, &format!("access:{serial}"))?.ok_or_else(|| {
            "This printer has no saved access code. Add it again from the printer screen."
                .to_string()
        })?;
        (
            printer.host.clone(),
            code,
            printer
                .connection
                .strip_prefix("cloud:")
                .map(str::to_string),
        )
    };
    let client = if let Some(region_name) = cloud {
        let data = lock_data(&state)?;
        let region = Region::parse(&region_name).map_err(|error| error.to_string())?;
        let uid = secret_get(&data, &format!("cloud-uid:{}", region_name_of(region)))?
            .ok_or_else(|| "Sign in to Bambu Cloud again. The user id is missing.".to_string())?;
        let token = secret_get(&data, &format!("cloud-token:{}", region_name_of(region)))?
            .ok_or_else(|| {
                "Sign in to Bambu Cloud again. The access token is missing.".to_string()
            })?;
        drop(data);
        LanClient::connect_cloud(region.mqtt_host(), &serial, &uid, &token)
            .map_err(|error| error.to_string())?
    } else {
        LanClient::connect_lan(&host, &serial, &code).map_err(|error| error.to_string())?
    };
    *lock_printer(&state)? = Some(client);
    Ok(())
}

#[tauri::command]
pub fn disconnect_printer(state: State<'_, AppState>) -> Result<(), String> {
    *lock_printer(&state)? = None;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    pub connected: bool,
    pub error: Option<String>,
    pub status: Option<myslicer_bambu::PrinterStatus>,
}

#[tauri::command]
pub fn printer_status(state: State<'_, AppState>) -> Result<StatusDto, String> {
    let printer = lock_printer(&state)?;
    let Some(client) = printer.as_ref() else {
        return Ok(StatusDto {
            connected: false,
            error: None,
            status: None,
        });
    };
    Ok(StatusDto {
        connected: true,
        error: client.last_error().map_err(|error| error.to_string())?,
        status: PrinterSession::status(client).map_err(|error| error.to_string())?,
    })
}

#[tauri::command]
pub fn printer_control(state: State<'_, AppState>, action: String) -> Result<(), String> {
    let printer = lock_printer(&state)?;
    let Some(client) = printer.as_ref() else {
        return Err("Connect to a printer before sending a command.".into());
    };
    match action.as_str() {
        "pause" => PrinterSession::pause(client).map_err(|error| error.to_string()),
        "resume" => PrinterSession::resume(client).map_err(|error| error.to_string()),
        "stop" => PrinterSession::stop(client).map_err(|error| error.to_string()),
        other => Err(format!("Unknown printer action '{other}'.")),
    }
}

#[tauri::command]
pub fn send_print(
    state: State<'_, AppState>,
    serial: String,
    file_path: String,
    plate: u32,
    slots: Vec<i32>,
) -> Result<(), String> {
    let (host, code) = {
        let data = lock_data(&state)?;
        let printer = data
            .config
            .printers
            .iter()
            .find(|printer| printer.serial == serial)
            .ok_or_else(|| format!("No saved printer has serial {serial}."))?;
        if printer.connection.starts_with("cloud") {
            return Err(
                "Sending a file uses the printer's LAN file service. Add the printer by its IP address."
                    .into(),
            );
        }
        let code = secret_get(&data, &format!("access:{serial}"))?
            .ok_or_else(|| "This printer has no saved access code.".to_string())?;
        (printer.host.clone(), code)
    };
    let bytes = std::fs::read(&file_path)
        .map_err(|error| format!("Could not read {file_path}: {error}"))?;
    let name = Path::new(&file_path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("job.gcode.3mf");
    let prepared = prepare_project_file(name, &bytes, plate, &slots, "1")
        .map_err(|error| error.to_string())?;
    upload_ftps(&host, &code, &prepared.remote_name, &bytes).map_err(|error| error.to_string())?;
    let printer = lock_printer(&state)?;
    let Some(client) = printer.as_ref() else {
        return Err("The file is on the printer, but MySlicer is not connected, so the print was not started. Connect and send again.".into());
    };
    client
        .send_json(&prepared.payload)
        .map_err(|error| error.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginDto {
    pub signed_in: bool,
    pub code_sent: bool,
    pub authenticator: bool,
    pub tfa_key: String,
    pub message: String,
}

#[tauri::command]
pub fn cloud_login(
    state: State<'_, AppState>,
    region: String,
    account: String,
    password: String,
) -> Result<LoginDto, String> {
    let region = Region::parse(&region).map_err(|error| error.to_string())?;
    let http = UreqHttp::new();
    match login_password(&http, region, account.trim(), &password)
        .map_err(|error| error.to_string())?
    {
        LoginOutcome::CodeSent => Ok(LoginDto {
            signed_in: false,
            code_sent: true,
            authenticator: false,
            tfa_key: String::new(),
            message: "Bambu emailed a sign-in code. Enter it to finish.".into(),
        }),
        LoginOutcome::Authenticator { tfa_key } => Ok(LoginDto {
            signed_in: false,
            code_sent: false,
            authenticator: true,
            tfa_key,
            message: "Enter the code from your authenticator app.".into(),
        }),
        LoginOutcome::SignedIn(session) => {
            store_cloud(&state, region, &session)?;
            Ok(LoginDto {
                signed_in: true,
                code_sent: false,
                authenticator: false,
                tfa_key: String::new(),
                message: "Signed in to Bambu Cloud. The password was not saved.".into(),
            })
        }
    }
}

#[tauri::command]
pub fn cloud_submit_code(
    state: State<'_, AppState>,
    region: String,
    account: String,
    code: String,
) -> Result<LoginDto, String> {
    let region = Region::parse(&region).map_err(|error| error.to_string())?;
    let http = UreqHttp::new();
    let session = login_code(&http, region, account.trim(), code.trim())
        .map_err(|error| error.to_string())?;
    store_cloud(&state, region, &session)?;
    Ok(LoginDto {
        signed_in: true,
        code_sent: false,
        authenticator: false,
        tfa_key: String::new(),
        message: "Signed in to Bambu Cloud.".into(),
    })
}

#[tauri::command]
pub fn cloud_submit_tfa(
    state: State<'_, AppState>,
    region: String,
    tfa_key: String,
    code: String,
) -> Result<LoginDto, String> {
    let region = Region::parse(&region).map_err(|error| error.to_string())?;
    let http = UreqHttp::new();
    let session =
        login_tfa(&http, region, tfa_key.trim(), code.trim()).map_err(|error| error.to_string())?;
    store_cloud(&state, region, &session)?;
    Ok(LoginDto {
        signed_in: true,
        code_sent: false,
        authenticator: false,
        tfa_key: String::new(),
        message: "Signed in with the authenticator code.".into(),
    })
}

fn store_cloud(
    state: &AppState,
    region: Region,
    session: &myslicer_bambu::SignedIn,
) -> Result<(), String> {
    let data = lock_data(state)?;
    let name = region_name_of(region);
    secret_set(&data, &format!("cloud-token:{name}"), &session.access_token)?;
    secret_set(&data, &format!("cloud-uid:{name}"), &session.uid)?;
    Ok(())
}

fn region_name_of(region: Region) -> &'static str {
    match region {
        Region::Us => "us",
        Region::Eu => "eu",
        Region::Cn => "cn",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudDeviceDto {
    pub serial: String,
    pub name: String,
    pub online: bool,
    pub model: String,
    pub has_access_code: bool,
}

#[tauri::command]
pub fn cloud_devices(
    state: State<'_, AppState>,
    region: String,
) -> Result<Vec<CloudDeviceDto>, String> {
    let region = Region::parse(&region).map_err(|error| error.to_string())?;
    let data = lock_data(&state)?;
    let token = secret_get(&data, &format!("cloud-token:{}", region_name_of(region)))?
        .ok_or_else(|| "Sign in to Bambu Cloud first.".to_string())?;
    let http = UreqHttp::new();
    let list = devices(&http, region, &token).map_err(|error| error.to_string())?;
    let mut saved = Vec::new();
    for device in &list {
        if !device.access_code.is_empty() {
            secret_set(
                &data,
                &format!("access:{}", device.serial),
                &device.access_code,
            )?;
        }
        saved.push(CloudDeviceDto {
            serial: device.serial.clone(),
            name: device.name.clone(),
            online: device.online,
            model: device.model.clone(),
            has_access_code: !device.access_code.is_empty(),
        });
    }
    Ok(saved)
}

#[tauri::command]
pub fn save_spool(state: State<'_, AppState>, spool: Spool) -> Result<Spool, String> {
    if spool.name.trim().is_empty() {
        return Err("Name the spool before saving it.".into());
    }
    if !myslicer_core::is_hex_color(&spool.color) {
        return Err("Spool color must be a #RRGGBB color.".into());
    }
    if !spool.remaining_grams.is_finite() || spool.remaining_grams < 0.0 {
        return Err("Remaining filament must be zero or a positive number of grams.".into());
    }
    let mut data = lock_data(&state)?;
    let mut spool = spool;
    if spool.id.is_empty() {
        spool.id = new_id();
    }
    if let Some(existing) = data
        .config
        .spools
        .iter_mut()
        .find(|item| item.id == spool.id)
    {
        *existing = spool.clone();
    } else {
        data.config.spools.push(spool.clone());
    }
    save_config(&data)?;
    Ok(spool)
}

#[tauri::command]
pub fn delete_spool(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut data = lock_data(&state)?;
    data.config.spools.retain(|spool| spool.id != id);
    for layout in &mut data.config.ams {
        for slot in &mut layout.slots {
            if slot.as_deref() == Some(id.as_str()) {
                *slot = None;
            }
        }
    }
    save_config(&data)
}

#[tauri::command]
pub fn set_ams(state: State<'_, AppState>, layout: AmsLayout) -> Result<(), String> {
    if layout.slots.len() > 16 {
        return Err("MySlicer 0.1.0 maps up to 16 AMS slots (four AMS units).".into());
    }
    let mut data = lock_data(&state)?;
    if let Some(existing) = data
        .config
        .ams
        .iter_mut()
        .find(|item| item.printer_serial == layout.printer_serial)
    {
        *existing = layout;
    } else {
        data.config.ams.push(layout);
    }
    save_config(&data)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshPlacement {
    pub path: String,
    pub center: [f64; 3],
    pub rotation_deg: [f64; 3],
    pub scale: [f64; 3],
    pub position: [f64; 3],
}

fn baked_triangles(placement: &MeshPlacement) -> Result<Vec<[[f64; 3]; 3]>, String> {
    let mesh = read_stl(Path::new(&placement.path)).map_err(|error| error.to_string())?;
    Ok(bake_mesh(
        &mesh.triangles,
        placement.center,
        placement.rotation_deg,
        placement.scale,
        placement.position,
    ))
}

fn store_world_mesh(
    session: &Path,
    name: &str,
    triangles: &[[[f64; 3]; 3]],
) -> Result<ImportedModel, String> {
    let mesh = Mesh {
        triangles: triangles.to_vec(),
    };
    let bounds = mesh.bounds().map_err(|error| error.to_string())?;
    let center = bounds.center();
    let id = new_id();
    let stl_path = session.join("models").join(format!("{id}.stl"));
    let preview_path = session.join("models").join(format!("{id}.mesh"));
    write_stl(&stl_path, name, triangles).map_err(|error| error.to_string())?;
    write_preview_mesh(&preview_path, triangles).map_err(|error| error.to_string())?;
    Ok(ImportedModel {
        object: ModelObject {
            id,
            name: name.to_string(),
            source_path: stl_path.display().to_string(),
            position: center,
            rotation_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            center,
            bounds_min: bounds.min,
            bounds_max: bounds.max,
            filament_index: 0,
            plate_id: "plate-1".into(),
            support_paint: Vec::new(),
            seam_paint: Vec::new(),
            fuzzy_paint: Vec::new(),
            color_paint: Vec::new(),
            brim_ears: Vec::new(),
            layer_bands: Vec::new(),
        },
        preview_path: preview_path.display().to_string(),
    })
}

#[tauri::command]
pub fn read_model_bytes(path: String) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|error| format!("Could not read {path}: {error}"))?;
    if bytes.len() > 32_000_000 {
        return Err(format!(
            "{path} is {} MB. MySlicer tessellates STEP files up to 32 MB.",
            bytes.len() / 1_000_000
        ));
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[tauri::command]
pub fn cut_model(
    state: State<'_, AppState>,
    placement: MeshPlacement,
    world_z: f64,
) -> Result<Vec<ImportedModel>, String> {
    let baked = baked_triangles(&placement)?;
    let (below, above) = cut_at_z(&baked, world_z).map_err(|error| error.to_string())?;
    let data = lock_data(&state)?;
    let stem = Path::new(&placement.path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("part");
    Ok(vec![
        store_world_mesh(&data.session, &format!("{stem} lower"), &below)?,
        store_world_mesh(&data.session, &format!("{stem} upper"), &above)?,
    ])
}

#[tauri::command]
pub fn boolean_models(
    state: State<'_, AppState>,
    left: MeshPlacement,
    right: MeshPlacement,
    operation: String,
) -> Result<ImportedModel, String> {
    let op = parse_boolean_op(&operation).map_err(|error| error.to_string())?;
    let a = baked_triangles(&left)?;
    let b = baked_triangles(&right)?;
    let result = mesh_boolean(&a, &b, op).map_err(|error| error.to_string())?;
    let data = lock_data(&state)?;
    let name = match operation.as_str() {
        "union" => "Union",
        "difference" => "Difference",
        "intersection" => "Intersection",
        _ => "Boolean",
    };
    store_world_mesh(&data.session, name, &result)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub volume: f64,
    pub triangles: usize,
}

#[tauri::command]
pub fn measure_model(placement: MeshPlacement) -> Result<Measurement, String> {
    let baked = baked_triangles(&placement)?;
    let mesh = Mesh {
        triangles: baked.clone(),
    };
    let bounds = mesh.bounds().map_err(|error| error.to_string())?;
    let size = bounds.size();
    let volume = mesh_volume(&baked).map_err(|error| error.to_string())?;
    Ok(Measurement {
        width: size[0],
        depth: size[1],
        height: size[2],
        volume,
        triangles: baked.len(),
    })
}

#[tauri::command]
pub fn emboss_model(
    state: State<'_, AppState>,
    placement: MeshPlacement,
    text: String,
    depth: f64,
) -> Result<ImportedModel, String> {
    let baked = baked_triangles(&placement)?;
    let raised = emboss_text(&baked, &text, depth).map_err(|error| error.to_string())?;
    let data = lock_data(&state)?;
    store_world_mesh(&data.session, &format!("{text} embossed"), &raised)
}

#[tauri::command]
pub fn insert_calibration(
    state: State<'_, AppState>,
    kind: String,
) -> Result<ImportedModel, String> {
    let (name, triangles) = calibration_mesh(&kind).map_err(|error| error.to_string())?;
    let data = lock_data(&state)?;
    store_mesh(&data.session, name, &triangles)
}

fn lock_camera(state: &AppState) -> Result<std::sync::MutexGuard<'_, Option<MjpegProxy>>, String> {
    state
        .camera
        .lock()
        .map_err(|_| "MySlicer could not lock the camera stream.".to_string())
}

#[tauri::command]
pub fn start_camera_stream(state: State<'_, AppState>, serial: String) -> Result<String, String> {
    let (host, code, port) = {
        let data = lock_data(&state)?;
        let printer = data
            .config
            .printers
            .iter()
            .find(|printer| printer.serial == serial)
            .ok_or_else(|| format!("No saved printer has serial {serial}."))?;
        let code = secret_get(&data, &format!("access:{serial}"))?
            .ok_or_else(|| "This printer has no saved access code.".to_string())?;
        let profile = myslicer_core::printer_profile(myslicer_core::X2D_ID)
            .map_err(|error| error.to_string())?;
        (printer.host.clone(), code, profile.camera_rtsps_port)
    };
    let ffmpeg_ready = std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    if !ffmpeg_ready {
        return Err("Install ffmpeg and leave it on PATH to decode the chamber camera.".into());
    }
    let url = rtsps_url(&host, &code, port).map_err(|error| error.to_string())?;
    let args = mjpeg_ffmpeg_args(&url);
    let proxy = MjpegProxy::start(Path::new("ffmpeg"), &args).map_err(|error| error.to_string())?;
    let listen = format!("http://127.0.0.1:{}/", proxy.port());
    *lock_camera(&state)? = Some(proxy);
    Ok(listen)
}

#[tauri::command]
pub fn stop_camera_stream(state: State<'_, AppState>) -> Result<(), String> {
    *lock_camera(&state)? = None;
    Ok(())
}

#[tauri::command]
pub fn camera_snapshot(state: State<'_, AppState>, serial: String) -> Result<String, String> {
    let data = lock_data(&state)?;
    let printer = data
        .config
        .printers
        .iter()
        .find(|printer| printer.serial == serial)
        .ok_or_else(|| format!("No saved printer has serial {serial}."))?;
    let code = secret_get(&data, &format!("access:{serial}"))?
        .ok_or_else(|| "This printer has no saved access code.".to_string())?;
    let output = data.session.join(format!("camera-{serial}.jpg"));
    let profile =
        myslicer_core::printer_profile(myslicer_core::X2D_ID).map_err(|error| error.to_string())?;
    capture_snapshot(
        Path::new("ffmpeg"),
        &printer.host,
        &code,
        profile.camera_rtsps_port,
        &output,
    )
    .map_err(|error| error.to_string())?;
    let bytes =
        std::fs::read(&output).map_err(|error| format!("Could not read the snapshot: {error}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}
