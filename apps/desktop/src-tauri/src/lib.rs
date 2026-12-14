mod commands;
mod state;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let menu = app_menu(app.handle())?;
            app.set_menu(menu)?;
            app.on_menu_event(|app, event| {
                let _ = app.emit("menu-action", event.id().as_ref());
            });
            app.manage(state::AppState::open().map_err(std::io::Error::other)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::startup,
            commands::engine_status,
            commands::set_engine_path,
            commands::set_printer_preset,
            commands::find_presets,
            commands::import_model,
            commands::insert_cube,
            commands::insert_calibration,
            commands::import_triangles,
            commands::read_model_bytes,
            commands::cut_model,
            commands::boolean_models,
            commands::measure_model,
            commands::emboss_model,
            commands::arrange_on_plate,
            commands::lay_flat,
            commands::seat,
            commands::save_project,
            commands::open_project,
            commands::slice,
            commands::preview_layer,
            commands::connector_capabilities,
            commands::list_library_machines,
            commands::discover_printers,
            commands::save_printer,
            commands::forget_printer,
            commands::connect_printer,
            commands::disconnect_printer,
            commands::printer_status,
            commands::printer_control,
            commands::send_print,
            commands::cloud_login,
            commands::cloud_submit_code,
            commands::cloud_submit_tfa,
            commands::cloud_devices,
            commands::save_spool,
            commands::delete_spool,
            commands::set_ams,
            commands::camera_snapshot,
            commands::start_camera_stream,
            commands::stop_camera_stream,
        ])
        .run(tauri::generate_context!())
        .expect("MySlicer failed to start");
}

fn app_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let file = Submenu::with_items(
        app,
        "File",
        true,
        &[
            &MenuItem::with_id(app, "import", "Import model…", true, Some("CmdOrCtrl+O"))?,
            &MenuItem::with_id(app, "open", "Open project…", true, None::<&str>)?,
            &MenuItem::with_id(app, "save", "Save project…", true, Some("CmdOrCtrl+S"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &MenuItem::with_id(app, "undo", "Undo", true, Some("CmdOrCtrl+Z"))?,
            &MenuItem::with_id(app, "redo", "Redo", true, Some("CmdOrCtrl+Shift+Z"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "View",
        true,
        &[
            &MenuItem::with_id(app, "prepare", "Prepare", true, Some("CmdOrCtrl+1"))?,
            &MenuItem::with_id(app, "preview", "Preview", true, Some("CmdOrCtrl+2"))?,
            &MenuItem::with_id(app, "printers", "Printers", true, Some("CmdOrCtrl+3"))?,
            &MenuItem::with_id(app, "filaments", "Filaments", true, Some("CmdOrCtrl+4"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "search", "Find setting…", true, Some("CmdOrCtrl+K"))?,
            &MenuItem::with_id(
                app,
                "advanced",
                "Toggle advanced settings",
                true,
                Some("CmdOrCtrl+J"),
            )?,
        ],
    )?;
    let printer = Submenu::with_items(
        app,
        "Printer",
        true,
        &[
            &MenuItem::with_id(app, "slice", "Slice plate", true, Some("CmdOrCtrl+Return"))?,
            &MenuItem::with_id(app, "discover", "Discover printers", true, None::<&str>)?,
        ],
    )?;
    let help = Submenu::with_items(
        app,
        "Help",
        true,
        &[&MenuItem::with_id(
            app,
            "shortcuts",
            "Keyboard shortcuts",
            true,
            None::<&str>,
        )?],
    )?;
    Menu::with_items(app, &[&file, &edit, &view, &printer, &help])
}
