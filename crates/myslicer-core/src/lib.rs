//! Shared slicing domain: projects, meshes, placement, and the settings catalog.
//!
//! Platform UI and printer I/O live in other crates. This crate does not open
//! sockets and does not spawn the slicer.

#![forbid(unsafe_code)]

mod arrange;
mod calibration;
mod emboss;
mod error;
mod gcode;
mod geometry;
mod library;
mod meshops;
mod model;
mod orient;
mod package;
mod preset;
mod settings;
mod sliceinfo;
mod stl;
mod threemf;

pub use arrange::{arrange, ArrangeItem, ArrangeOutput, Placed};
pub use calibration::calibration_mesh;
pub use emboss::emboss_text;
pub use error::CoreError;
pub use gcode::{parse_layer, LayerPreview, Segment};
pub use geometry::{seat_on_bed, threemf_transform, transform_point, world_bounds, Bounds, Vec3};
pub use library::{load_profile_library, LibraryMachine, NamedProfile, ProfileLibrary};
pub use meshops::{bake_mesh, cut_at_z, mesh_boolean, mesh_volume, parse_boolean_op, BooleanOp};
pub use model::{
    is_hex_color, validate_project, BrimEar, FacetPaint, Filament, LayerBand, ModelObject, Plate,
    Project, FILAMENT_MATERIALS,
};
pub use orient::lay_flat_rotation;
pub use package::{pack_project, unpack_project, SessionDir};
pub use preset::{
    filament_orca_extras, filament_preset, printer_limits_json, printer_orca_json, printer_profile,
    PrinterProfile, X2D_ID,
};
pub use settings::{
    catalog, export_orca_map, validate_values, Catalog, Setting, DEFAULT_CATALOG_JSON,
};
pub use sliceinfo::{parse_slice_info, SliceInfo};
pub use stl::{cube_triangles, read_stl, write_preview_mesh, write_stl, Mesh};
pub use threemf::{read_3mf_meshes, read_zip_entry_ending_with, write_3mf, MeshObject};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
