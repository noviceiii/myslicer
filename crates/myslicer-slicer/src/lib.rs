//! Runs OrcaSlicer as a separate process. MySlicer does not link libslic3r.

#![forbid(unsafe_code)]

mod engine;
mod job;

pub use engine::{
    bundled_engine_candidates, command_args, default_install_candidates, find_named_presets,
    resolve_engine, search_path, CommandRunner, EngineSource, ResolvedEngine, RunOutput,
    SlicerError, SystemRunner,
};
pub use job::{slice_project, SliceReport};
