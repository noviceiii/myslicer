use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use socket2::{Domain, Protocol, Socket, Type};

use crate::error::ProtocolError;
use crate::ssdp::{parse_advertisement, Advertisement};

pub const SEARCH_PACKET: &str = "\
M-SEARCH * HTTP/1.1\r\n\
HOST: 239.255.255.250:2021\r\n\
MAN: \"ssdp:discover\"\r\n\
MX: 1\r\n\
ST: urn:bambulab-com:device:3dprinter:1\r\n\r\n";

#[derive(Debug)]
pub struct Discovery {
    pub printers: Vec<Advertisement>,
    pub rejected: u32,
}

pub fn discover(timeout: Duration) -> Result<Discovery, ProtocolError> {
    if timeout < Duration::from_millis(200) || timeout > Duration::from_secs(15) {
        return Err(ProtocolError::Message(
            "Printer discovery must wait between 0.2 and 15 seconds.".into(),
        ));
    }
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).map_err(|error| {
        ProtocolError::io("Could not open a UDP socket for printer discovery.", error)
    })?;
    socket
        .set_reuse_address(true)
        .map_err(|error| ProtocolError::io("Could not share UDP port 2021.", error))?;
    #[cfg(unix)]
    socket.set_reuse_port(true).map_err(|error| {
        ProtocolError::io("Could not set SO_REUSEPORT on UDP port 2021.", error)
    })?;
    let _ = socket.set_broadcast(true);
    let addr: SocketAddr = "0.0.0.0:2021".parse().expect("static address");
    socket.bind(&addr.into()).map_err(|error| {
        ProtocolError::Message(format!(
            "Could not listen on UDP port 2021 ({error}). Close Bambu Studio if it is running, then try discovery again. You can still add the printer by IP."
        ))
    })?;
    socket
        .set_read_timeout(Some(Duration::from_millis(200)))
        .map_err(|error| ProtocolError::io("Could not set the discovery timeout.", error))?;
    let udp: UdpSocket = socket.into();
    let probe = SEARCH_PACKET.as_bytes();
    udp.send_to(probe, "239.255.255.250:2021")
        .map_err(|error| ProtocolError::io("Could not send a printer discovery probe.", error))?;
    let started = Instant::now();
    let mut printers = Vec::new();
    let mut rejected = 0u32;
    let mut buf = [0u8; 8192];
    while started.elapsed() < timeout {
        match udp.recv_from(&mut buf) {
            Ok((size, _from)) => match std::str::from_utf8(&buf[..size]) {
                Ok(text) => match parse_advertisement(text) {
                    Ok(advert) => {
                        if !printers
                            .iter()
                            .any(|have: &Advertisement| have.serial == advert.serial)
                        {
                            printers.push(advert);
                        }
                    }
                    Err(_) => rejected += 1,
                },
                Err(_) => rejected += 1,
            },
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut => {}
            Err(error) => {
                return Err(ProtocolError::io(
                    "Printer discovery stopped while reading announcements.",
                    error,
                ))
            }
        }
    }
    printers.sort_by(|a, b| a.serial.cmp(&b.serial));
    Ok(Discovery { printers, rejected })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_matches_the_documented_msearch() {
        assert!(SEARCH_PACKET.starts_with("M-SEARCH * HTTP/1.1\r\n"));
        assert!(SEARCH_PACKET.contains("ST: urn:bambulab-com:device:3dprinter:1\r\n"));
        assert!(SEARCH_PACKET.contains("HOST: 239.255.255.250:2021\r\n"));
    }
}
