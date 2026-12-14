//! Clean-room Bambu Lab client.
//!
//! Message shapes follow the public OpenBambuAPI notes. This crate does not
//! copy Bambu Studio, OrcaSlicer, or other implementations.

#![deny(unsafe_code)]

mod camera;
mod cloud;
mod codec;
mod commands;
mod connection;
mod connector;
mod discovery;
mod error;
mod ftp;
mod redact;
mod report;
mod ssdp;

pub use camera::{
    capture_snapshot, explain_ffmpeg_failure, ffmpeg_args, mjpeg_ffmpeg_args, rtsps_url, MjpegProxy,
};
pub use cloud::{
    devices, login_code, login_password, login_tfa, CloudDevice, CloudHttp, LoginOutcome, Region,
    SignedIn, UreqHttp,
};
pub use commands::{ams_mapping, prepare_project_file, PreparedSend};
pub use connection::{handshake, LanClient, MqttEndpoint};
pub use connector::{BambuConnector, PrinterCapabilities, PrinterConnector, PrinterSession};
pub use discovery::{discover, SEARCH_PACKET};
pub use error::ProtocolError;
pub use ftp::upload_ftps;
pub use redact::redact;
pub use report::{merge_report, parse_status, PrinterStatus};
pub use ssdp::{parse_advertisement, Advertisement};
