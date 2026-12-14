use crate::error::ProtocolError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advertisement {
    pub serial: String,
    pub host: String,
    pub model: String,
    pub name: String,
    pub connect: String,
    pub firmware: String,
}

pub fn parse_advertisement(packet: &str) -> Result<Advertisement, ProtocolError> {
    let mut lines = packet.split('\n').map(|line| line.trim_end_matches('\r'));
    let start = lines.next().unwrap_or("").trim();
    if start != "NOTIFY * HTTP/1.1" && start != "HTTP/1.1 200 OK" {
        return Err(ProtocolError::Message(
            "This UDP packet is not a Bambu printer announcement.".into(),
        ));
    }
    let mut headers = std::collections::BTreeMap::<String, String>::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            return Err(ProtocolError::Message(format!(
                "The printer announcement has a broken header: {line}"
            )));
        };
        headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
    }
    let serial = headers.get("usn").cloned().unwrap_or_default();
    let host = headers.get("location").cloned().unwrap_or_default();
    if !is_serial(&serial) || host.is_empty() {
        return Err(ProtocolError::Message(
            "The printer announcement is missing a serial or an IP address.".into(),
        ));
    }
    let model = headers
        .get("devmodel.bambu.com")
        .cloned()
        .unwrap_or_else(|| "unknown".into());
    let name = headers
        .get("devname.bambu.com")
        .filter(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| model.clone());
    Ok(Advertisement {
        serial,
        host,
        model,
        name,
        connect: headers
            .get("devconnect.bambu.com")
            .cloned()
            .unwrap_or_default(),
        firmware: headers
            .get("devversion.bambu.com")
            .cloned()
            .unwrap_or_default(),
    })
}

fn is_serial(value: &str) -> bool {
    let len = value.len();
    (8..=32).contains(&len) && value.chars().all(|ch| ch.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_notify_with_a_bare_line_feed() {
        let packet = "\
NOTIFY * HTTP/1.1\r\n\
Host: 239.255.255.250:1990\r\n\
Location: 10.13.1.30\r\n\
NT: urn:bambulab-com:device:3dprinter:1\r\n\
USN: 22E8BJ610801473\n\
DevModel.bambu.com: N7\r\n\
DevName.bambu.com: Bench\r\n\
DevConnect.bambu.com: lan\r\n\
DevVersion.bambu.com: 01.02.00.00\r\n\
\r\n";
        let advert = parse_advertisement(packet).unwrap();
        assert_eq!(advert.serial, "22E8BJ610801473");
        assert_eq!(advert.host, "10.13.1.30");
        assert_eq!(advert.model, "N7");
        assert_eq!(advert.name, "Bench");
        assert_eq!(advert.connect, "lan");
        assert_eq!(advert.firmware, "01.02.00.00");
    }

    #[test]
    fn rejects_a_packet_without_a_serial() {
        let error =
            parse_advertisement("HTTP/1.1 200 OK\r\nLocation: 10.0.0.2\r\n\r\n").unwrap_err();
        assert!(error.to_string().contains("serial"));
    }
}
