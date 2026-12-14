use std::io::{Read, Write};

use crate::error::ProtocolError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    Connack { return_code: u8 },
    Publish { topic: String, payload: Vec<u8> },
    Puback { id: u16 },
    Suback,
    Pingresp,
    Other { kind: u8 },
}

pub fn connect_packet(client_id: &str, username: &str, password: &str, keep_alive: u16) -> Vec<u8> {
    let mut body = Vec::new();
    write_str(&mut body, "MQTT");
    body.push(4);
    body.push(0xC2);
    body.extend_from_slice(&keep_alive.to_be_bytes());
    write_str(&mut body, client_id);
    write_str(&mut body, username);
    write_str(&mut body, password);
    frame(0x10, &body)
}

pub fn subscribe_packet(id: u16, topic: &str) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&id.to_be_bytes());
    write_str(&mut body, topic);
    body.push(0);
    frame(0x82, &body)
}

pub fn publish_packet(topic: &str, payload: &[u8], packet_id: Option<u16>) -> Vec<u8> {
    let mut body = Vec::new();
    write_str(&mut body, topic);
    let header = if let Some(id) = packet_id {
        body.extend_from_slice(&id.to_be_bytes());
        0x32
    } else {
        0x30
    };
    body.extend_from_slice(payload);
    frame(header, &body)
}

pub fn pingreq() -> Vec<u8> {
    vec![0xC0, 0x00]
}

pub fn read_packet<R: Read>(reader: &mut R) -> Result<Incoming, ProtocolError> {
    let mut header = [0u8; 1];
    reader
        .read_exact(&mut header)
        .map_err(|error| ProtocolError::io("The printer closed the MQTT connection.", error))?;
    let remaining = read_remaining(reader)?;
    if remaining > 2_000_000 {
        return Err(ProtocolError::Message(
            "The printer sent an MQTT packet larger than 2 MB.".into(),
        ));
    }
    let mut body = vec![0u8; remaining];
    reader
        .read_exact(&mut body)
        .map_err(|error| ProtocolError::io("The MQTT packet ended early.", error))?;
    parse(header[0], &body)
}

pub fn write_all<W: Write>(writer: &mut W, bytes: &[u8]) -> Result<(), ProtocolError> {
    writer
        .write_all(bytes)
        .map_err(|error| ProtocolError::io("Could not write to the printer.", error))
}

fn parse(header: u8, body: &[u8]) -> Result<Incoming, ProtocolError> {
    match header >> 4 {
        2 => {
            if body.len() < 2 {
                return Err(ProtocolError::Message(
                    "The printer sent a short CONNACK.".into(),
                ));
            }
            Ok(Incoming::Connack {
                return_code: body[1],
            })
        }
        3 => {
            if body.len() < 2 {
                return Err(ProtocolError::Message(
                    "The printer sent a short PUBLISH.".into(),
                ));
            }
            let topic_len = u16::from_be_bytes([body[0], body[1]]) as usize;
            if body.len() < 2 + topic_len {
                return Err(ProtocolError::Message(
                    "The printer sent a truncated topic.".into(),
                ));
            }
            let topic = String::from_utf8_lossy(&body[2..2 + topic_len]).into_owned();
            let mut rest = &body[2 + topic_len..];
            let qos = (header >> 1) & 0x03;
            if qos > 0 {
                if rest.len() < 2 {
                    return Err(ProtocolError::Message(
                        "The printer sent a short QoS publish.".into(),
                    ));
                }
                rest = &rest[2..];
            }
            Ok(Incoming::Publish {
                topic,
                payload: rest.to_vec(),
            })
        }
        4 => {
            if body.len() < 2 {
                return Err(ProtocolError::Message(
                    "The printer sent a short PUBACK.".into(),
                ));
            }
            Ok(Incoming::Puback {
                id: u16::from_be_bytes([body[0], body[1]]),
            })
        }
        9 => Ok(Incoming::Suback),
        13 => Ok(Incoming::Pingresp),
        kind => Ok(Incoming::Other { kind }),
    }
}

fn frame(header: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![header];
    encode_remaining(body.len(), &mut out);
    out.extend_from_slice(body);
    out
}

fn encode_remaining(mut value: usize, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value % 128) as u8;
        value /= 128;
        if value > 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn read_remaining<R: Read>(reader: &mut R) -> Result<usize, ProtocolError> {
    let mut value = 0usize;
    let mut shift = 0;
    for _ in 0..4 {
        let mut byte = [0u8; 1];
        reader
            .read_exact(&mut byte)
            .map_err(|error| ProtocolError::io("The MQTT header ended early.", error))?;
        value += ((byte[0] & 0x7F) as usize) << shift;
        if byte[0] & 0x80 == 0 {
            return Ok(value);
        }
        shift += 7;
    }
    Err(ProtocolError::Message(
        "The printer sent an MQTT length that is too wide.".into(),
    ))
}

fn write_str(out: &mut Vec<u8>, text: &str) {
    let bytes = text.as_bytes();
    let len = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&bytes[..len as usize]);
}

pub fn connack_meaning(code: u8) -> &'static str {
    match code {
        0 => "accepted",
        4 => "The access code was rejected.",
        5 => "The printer refused this connection.",
        _ => "The printer rejected the MQTT connection.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn connect_roundtrip_header_and_connack() {
        let packet = connect_packet("myslicer", "bblp", "secret", 30);
        assert_eq!(packet[0], 0x10);
        assert!(packet.windows(4).any(|window| window == b"MQTT"));
        assert!(packet.windows(6).any(|window| window == b"secret"));
        let mut cursor = Cursor::new(vec![0x20, 0x02, 0x00, 0x00]);
        assert_eq!(
            read_packet(&mut cursor).unwrap(),
            Incoming::Connack { return_code: 0 }
        );
    }

    #[test]
    fn publish_roundtrip() {
        let packet = publish_packet("device/ABC/report", br#"{"print":{}}"#, None);
        let mut cursor = Cursor::new(packet);
        match read_packet(&mut cursor).unwrap() {
            Incoming::Publish { topic, payload } => {
                assert_eq!(topic, "device/ABC/report");
                assert_eq!(payload, br#"{"print":{}}"#);
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
