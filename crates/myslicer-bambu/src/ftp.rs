use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use openssl::ssl::{Ssl, SslConnector, SslMethod, SslSession, SslVerifyMode};

use crate::commands::sanitize_remote_name;
use crate::error::ProtocolError;

pub fn pasv_port(reply: &str) -> Result<u16, ProtocolError> {
    let start = reply.find('(').ok_or_else(|| {
        ProtocolError::Message(format!(
            "The printer's PASV reply was not understood: {reply}"
        ))
    })?;
    let end = reply[start..]
        .find(')')
        .map(|index| start + index)
        .ok_or_else(|| {
            ProtocolError::Message(format!(
                "The printer's PASV reply was not understood: {reply}"
            ))
        })?;
    let parts: Vec<&str> = reply[start + 1..end].split(',').collect();
    if parts.len() != 6 {
        return Err(ProtocolError::Message(format!(
            "The printer's PASV reply was not understood: {reply}"
        )));
    }
    let high: u16 = parts[4].trim().parse().map_err(|_| {
        ProtocolError::Message(format!(
            "The printer's PASV reply was not understood: {reply}"
        ))
    })?;
    let low: u16 = parts[5].trim().parse().map_err(|_| {
        ProtocolError::Message(format!(
            "The printer's PASV reply was not understood: {reply}"
        ))
    })?;
    Ok(high.saturating_mul(256).saturating_add(low))
}

pub fn upload_via<S, D>(
    control: &mut S,
    user: &str,
    password: &str,
    remote: &str,
    bytes: &[u8],
    protected: bool,
    mut open_data: impl FnMut(u16) -> std::io::Result<D>,
) -> Result<(), ProtocolError>
where
    S: Read + Write,
    D: Read + Write,
{
    let remote = sanitize_remote_name(remote)?;
    expect(control, 220)?;
    write_line(control, &format!("USER {user}"))?;
    expect(control, 331)?;
    write_line(control, &format!("PASS {password}"))?;
    expect(control, 230)?;
    if protected {
        write_line(control, "PBSZ 0")?;
        expect(control, 200)?;
        write_line(control, "PROT P")?;
        expect(control, 200)?;
    }
    write_line(control, "TYPE I")?;
    expect(control, 200)?;
    write_line(control, "PASV")?;
    let passive = read_reply(control)?;
    if !passive.starts_with("227") {
        return Err(ProtocolError::Message(format!(
            "The printer did not open a data port: {passive}"
        )));
    }
    let port = pasv_port(&passive)?;
    let mut data = open_data(port).map_err(|error| {
        ProtocolError::io(
            "Could not open the printer's file-transfer connection.",
            error,
        )
    })?;
    write_line(control, &format!("STOR {remote}"))?;
    expect(control, 150)?;
    data.write_all(bytes)
        .map_err(|error| ProtocolError::io("The file upload to the printer stopped.", error))?;
    data.flush()
        .map_err(|error| ProtocolError::io("The file upload to the printer stopped.", error))?;
    drop(data);
    expect(control, 226)?;
    Ok(())
}

pub fn upload_ftps(
    host: &str,
    access_code: &str,
    remote: &str,
    bytes: &[u8],
) -> Result<(), ProtocolError> {
    let mut control = tls_connect(host, 990, None)?;
    let session = control
        .ssl()
        .session()
        .map(|session| session.to_owned())
        .ok_or_else(|| {
            ProtocolError::Message(
                "The printer's file connection did not offer a TLS session to reuse.".into(),
            )
        })?;
    upload_via(
        &mut control,
        "bblp",
        access_code,
        remote,
        bytes,
        true,
        |port| {
            let stream = tls_connect_session(host, port, &session)?;
            Ok(stream)
        },
    )
}

#[allow(unsafe_code)]
fn tls_connect(
    host: &str,
    port: u16,
    session: Option<&SslSession>,
) -> Result<openssl::ssl::SslStream<TcpStream>, ProtocolError> {
    let address = (host, port)
        .to_socket_addrs()
        .map_err(|error| ProtocolError::io(format!("Could not resolve {host}"), error))?
        .next()
        .ok_or_else(|| ProtocolError::Message(format!("Could not resolve {host}.")))?;
    let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(15))
        .map_err(|error| ProtocolError::io(format!("Could not connect to {host}:{port}"), error))?;
    tcp.set_read_timeout(Some(Duration::from_secs(30)))
        .map_err(|error| {
            ProtocolError::io("Could not set a timeout on the printer connection.", error)
        })?;
    tcp.set_write_timeout(Some(Duration::from_secs(30)))
        .map_err(|error| {
            ProtocolError::io("Could not set a timeout on the printer connection.", error)
        })?;
    let mut builder = SslConnector::builder(SslMethod::tls_client()).map_err(|error| {
        ProtocolError::Message(format!("Could not prepare TLS for the printer: {error}"))
    })?;
    builder.set_verify(SslVerifyMode::NONE);
    let connector = builder.build();
    if let Some(session) = session {
        let mut ssl = Ssl::new(connector.context()).map_err(|error| {
            ProtocolError::Message(format!("Could not prepare the file connection: {error}"))
        })?;
        // SAFETY: openssl marks session reuse unsafe. The session object was
        // created by this process from the control connection above, and it is
        // only used for the matching data connection.
        let reused = unsafe { ssl.set_session(session) };
        reused.map_err(|error| {
            ProtocolError::Message(format!(
                "Could not reuse the printer TLS session for the file transfer: {error}"
            ))
        })?;
        return ssl.connect(tcp).map_err(|error| {
            ProtocolError::Message(format!(
                "The printer refused the secure file connection: {error}"
            ))
        });
    }
    connector
        .configure()
        .map_err(|error| {
            ProtocolError::Message(format!("Could not prepare TLS for the printer: {error}"))
        })?
        .verify_hostname(false)
        .connect(host, tcp)
        .map_err(|error| {
            ProtocolError::Message(format!("Could not start TLS with the printer: {error}"))
        })
}

fn tls_connect_session(
    host: &str,
    port: u16,
    session: &SslSession,
) -> std::io::Result<openssl::ssl::SslStream<TcpStream>> {
    tls_connect(host, port, Some(session)).map_err(|error| std::io::Error::other(error.to_string()))
}

fn write_line<S: Write>(stream: &mut S, line: &str) -> Result<(), ProtocolError> {
    stream
        .write_all(format!("{line}\r\n").as_bytes())
        .map_err(|error| ProtocolError::io("Could not write an FTP command.", error))
}

fn expect<S: Read>(stream: &mut S, code: u16) -> Result<(), ProtocolError> {
    let reply = read_reply(stream)?;
    if reply.starts_with(&format!("{code}")) {
        Ok(())
    } else {
        Err(ProtocolError::Message(format!(
            "The printer replied '{reply}' instead of {code}."
        )))
    }
}

fn read_reply<S: Read>(stream: &mut S) -> Result<String, ProtocolError> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let read = stream
            .read(&mut byte)
            .map_err(|error| ProtocolError::io("The printer closed the file connection.", error))?;
        if read == 0 {
            return Err(ProtocolError::Message(
                "The printer closed the file connection.".into(),
            ));
        }
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
    }
    Ok(String::from_utf8_lossy(&line).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn reads_a_pasv_port() {
        assert_eq!(
            pasv_port("227 Entering Passive Mode (192,168,1,9,7,200)").unwrap(),
            7 * 256 + 200
        );
    }

    #[test]
    fn uploads_over_a_plain_control_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut control, _) = listener.accept().unwrap();
            control
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            control
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            control.write_all(b"220 ready\r\n").unwrap();
            assert!(read_line(&mut control).starts_with("USER"));
            control.write_all(b"331 password\r\n").unwrap();
            assert!(read_line(&mut control).starts_with("PASS"));
            control.write_all(b"230 in\r\n").unwrap();
            assert!(read_line(&mut control).starts_with("TYPE"));
            control.write_all(b"200 type\r\n").unwrap();
            assert!(read_line(&mut control).starts_with("PASV"));
            let data_listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = data_listener.local_addr().unwrap().port();
            let reply = format!(
                "227 Entering Passive Mode (127,0,0,1,{},{})\r\n",
                port / 256,
                port % 256
            );
            control.write_all(reply.as_bytes()).unwrap();
            let stor = read_line(&mut control);
            assert!(stor.contains("STOR job.gcode.3mf"), "{stor}");
            control.write_all(b"150 go\r\n").unwrap();
            let (mut data, _) = data_listener.accept().unwrap();
            let mut got = Vec::new();
            data.read_to_end(&mut got).unwrap();
            control.write_all(b"226 done\r\n").unwrap();
            assert_eq!(got, b"mesh");
        });
        let mut control = TcpStream::connect(address).unwrap();
        control
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        control
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        upload_via(
            &mut control,
            "bblp",
            "code",
            "job.gcode.3mf",
            b"mesh",
            false,
            |port| TcpStream::connect(("127.0.0.1", port)),
        )
        .unwrap();
        server.join().unwrap();
    }

    fn read_line(stream: &mut TcpStream) -> String {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            stream.read_exact(&mut byte).unwrap();
            if byte[0] == b'\n' {
                break;
            }
            line.push(byte[0]);
        }
        String::from_utf8_lossy(&line).into_owned()
    }
}
