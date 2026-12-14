//! Bambu Lab is the first printer connector.
//!
//! Another vendor implements the same two traits in its own crate. Discovery,
//! cloud login, and the camera stay off unless that connector says it supports
//! them.

use std::time::Duration;

use serde::Serialize;

use crate::connection::LanClient;
use crate::discovery::{discover, Discovery};
use crate::error::ProtocolError;
use crate::report::PrinterStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterCapabilities {
    pub id: &'static str,
    pub vendor: &'static str,
    pub discover: bool,
    pub connect: bool,
    pub cloud: bool,
    pub status: bool,
    pub upload: bool,
    pub start: bool,
    pub pause: bool,
    pub stop: bool,
    pub camera: bool,
    pub ams: bool,
}

pub trait PrinterConnector {
    fn capabilities(&self) -> PrinterCapabilities;
    fn discover(&self, timeout: Duration) -> Result<Discovery, ProtocolError>;
}

pub trait PrinterSession {
    fn status(&self) -> Result<Option<PrinterStatus>, ProtocolError>;
    fn pause(&self) -> Result<(), ProtocolError>;
    fn resume(&self) -> Result<(), ProtocolError>;
    fn stop(&self) -> Result<(), ProtocolError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct BambuConnector;

impl PrinterConnector for BambuConnector {
    fn capabilities(&self) -> PrinterCapabilities {
        PrinterCapabilities {
            id: "bambu",
            vendor: "Bambu Lab",
            discover: true,
            connect: true,
            cloud: true,
            status: true,
            upload: true,
            start: true,
            pause: true,
            stop: true,
            camera: true,
            ams: true,
        }
    }

    fn discover(&self, timeout: Duration) -> Result<Discovery, ProtocolError> {
        discover(timeout)
    }
}

impl PrinterSession for LanClient {
    fn status(&self) -> Result<Option<PrinterStatus>, ProtocolError> {
        LanClient::status(self)
    }

    fn pause(&self) -> Result<(), ProtocolError> {
        LanClient::pause(self)
    }

    fn resume(&self) -> Result<(), ProtocolError> {
        LanClient::resume(self)
    }

    fn stop(&self) -> Result<(), ProtocolError> {
        LanClient::stop_print(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bambu_is_the_connector_with_cloud_camera_and_ams() {
        let caps = BambuConnector.capabilities();
        assert_eq!(caps.id, "bambu");
        assert_eq!(caps.vendor, "Bambu Lab");
        assert!(caps.discover && caps.cloud && caps.camera && caps.ams);
        assert!(caps.pause && caps.stop && caps.upload);
    }
}
