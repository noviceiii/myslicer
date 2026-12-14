use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use native_tls::{TlsConnector, TlsStream};
use serde_json::Value;

use crate::codec::{self, Incoming};
use crate::commands::control_payload;
use crate::error::ProtocolError;
use crate::report::{merge_report, parse_status, PrinterStatus};

#[derive(Clone)]
pub struct MqttEndpoint {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub serial: String,
}

struct Pending {
    payload: String,
    done: Sender<Result<(), String>>,
}

pub struct LanClient {
    status: Arc<Mutex<Option<PrinterStatus>>>,
    error: Arc<Mutex<Option<String>>>,
    commands: Sender<Pending>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl LanClient {
    pub fn connect_lan(host: &str, serial: &str, access_code: &str) -> Result<Self, ProtocolError> {
        let mut stream = tls_connect(host, 8883, true)?;
        let endpoint = MqttEndpoint {
            host: host.to_string(),
            port: 8883,
            username: "bblp".into(),
            password: access_code.to_string(),
            serial: serial.to_string(),
        };
        handshake(&mut stream, &endpoint)?;
        set_loop_timeout(stream.get_mut())?;
        Self::spawn(stream, endpoint.serial)
    }

    pub fn connect_cloud(
        host: &str,
        serial: &str,
        uid: &str,
        token: &str,
    ) -> Result<Self, ProtocolError> {
        let mut stream = tls_connect(host, 8883, false)?;
        let endpoint = MqttEndpoint {
            host: host.to_string(),
            port: 8883,
            username: format!("u_{uid}"),
            password: token.to_string(),
            serial: serial.to_string(),
        };
        handshake(&mut stream, &endpoint)?;
        set_loop_timeout(stream.get_mut())?;
        Self::spawn(stream, endpoint.serial)
    }

    pub fn status(&self) -> Result<Option<PrinterStatus>, ProtocolError> {
        Ok(self
            .status
            .lock()
            .map_err(|_| ProtocolError::Message("The printer status lock failed.".into()))?
            .clone())
    }

    pub fn last_error(&self) -> Result<Option<String>, ProtocolError> {
        Ok(self
            .error
            .lock()
            .map_err(|_| ProtocolError::Message("The printer error lock failed.".into()))?
            .clone())
    }

    pub fn pause(&self) -> Result<(), ProtocolError> {
        self.control("pause")
    }

    pub fn resume(&self) -> Result<(), ProtocolError> {
        self.control("resume")
    }

    pub fn stop_print(&self) -> Result<(), ProtocolError> {
        self.control("stop")
    }

    pub fn send_json(&self, value: &Value) -> Result<(), ProtocolError> {
        self.publish(value.to_string())
    }

    fn control(&self, command: &str) -> Result<(), ProtocolError> {
        let payload = control_payload(command, "1")?;
        self.publish(payload.to_string())
    }

    fn publish(&self, payload: String) -> Result<(), ProtocolError> {
        let (done, wait) = mpsc::channel();
        self.commands
            .send(Pending { payload, done })
            .map_err(|_| ProtocolError::Message("The printer connection is closed.".into()))?;
        wait.recv_timeout(Duration::from_secs(8))
            .map_err(|_| {
                ProtocolError::Message("The printer did not acknowledge the command.".into())
            })?
            .map_err(ProtocolError::Message)
    }

    fn spawn<S>(stream: S, serial: String) -> Result<Self, ProtocolError>
    where
        S: Read + Write + Send + 'static,
    {
        let (commands, inbox) = mpsc::channel();
        let status = Arc::new(Mutex::new(None));
        let error = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let topic = format!("device/{serial}/request");
        let status_thread = Arc::clone(&status);
        let error_thread = Arc::clone(&error);
        let stop_thread = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            if let Err(message) = serve(stream, &topic, &inbox, &status_thread, &stop_thread) {
                if let Ok(mut slot) = error_thread.lock() {
                    *slot = Some(message);
                }
            }
        });
        Ok(Self {
            status,
            error,
            commands,
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for LanClient {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn handshake<S: Read + Write>(
    stream: &mut S,
    endpoint: &MqttEndpoint,
) -> Result<(), ProtocolError> {
    validate_serial(&endpoint.serial)?;
    let client_id = format!("myslicer-{}", endpoint.serial);
    codec::write_all(
        stream,
        &codec::connect_packet(&client_id, &endpoint.username, &endpoint.password, 30),
    )?;
    match codec::read_packet(stream)? {
        Incoming::Connack { return_code: 0 } => {}
        Incoming::Connack { return_code } => {
            return Err(ProtocolError::Message(
                codec::connack_meaning(return_code).into(),
            ));
        }
        _ => {
            return Err(ProtocolError::Message(
                "The printer did not accept the MQTT connection.".into(),
            ))
        }
    }
    codec::write_all(
        stream,
        &codec::subscribe_packet(1, &format!("device/{}/report", endpoint.serial)),
    )?;
    match codec::read_packet(stream)? {
        Incoming::Suback => {}
        _ => {
            return Err(ProtocolError::Message(
                "The printer did not confirm the status subscription.".into(),
            ))
        }
    }
    let push = control_payload("pushall", "0")?;
    codec::write_all(
        stream,
        &codec::publish_packet(
            &format!("device/{}/request", endpoint.serial),
            push.to_string().as_bytes(),
            None,
        ),
    )?;
    Ok(())
}

fn serve<S: Read + Write>(
    mut stream: S,
    request_topic: &str,
    inbox: &Receiver<Pending>,
    status: &Mutex<Option<PrinterStatus>>,
    stop: &AtomicBool,
) -> Result<(), String> {
    let mut merged = Value::Null;
    let mut next_id: u16 = 2;
    let mut waiting: Option<(u16, Sender<Result<(), String>>)> = None;
    let mut last_ping = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        if waiting.is_none() {
            if let Ok(pending) = inbox.try_recv() {
                let id = next_id;
                next_id = next_id.wrapping_add(1).max(2);
                if let Err(error) = codec::write_all(
                    &mut stream,
                    &codec::publish_packet(request_topic, pending.payload.as_bytes(), Some(id)),
                ) {
                    let _ = pending.done.send(Err(error.to_string()));
                    return Err(error.to_string());
                }
                waiting = Some((id, pending.done));
            }
        }
        match codec::read_packet(&mut stream) {
            Ok(Incoming::Publish { payload, .. }) => {
                if let Ok(value) = serde_json::from_slice::<Value>(&payload) {
                    if merged.is_null() {
                        merged = value;
                    } else {
                        merge_report(&mut merged, &value);
                    }
                    if let Ok(parsed) = parse_status(&merged) {
                        if let Ok(mut slot) = status.lock() {
                            *slot = Some(parsed);
                        }
                    }
                }
            }
            Ok(Incoming::Puback { id }) => {
                if let Some((expected, done)) = waiting.take() {
                    if expected == id {
                        let _ = done.send(Ok(()));
                    } else {
                        let _ = done.send(Err(format!(
                            "The printer acknowledged packet {id}, not {expected}."
                        )));
                    }
                }
            }
            Ok(_) => {}
            Err(error) if error.is_timeout() => {}
            Err(error) => {
                if let Some((_, done)) = waiting.take() {
                    let _ = done.send(Err(error.to_string()));
                }
                return Err(error.to_string());
            }
        }
        if last_ping.elapsed() >= Duration::from_secs(15) {
            let _ = codec::write_all(&mut stream, &codec::pingreq());
            last_ping = Instant::now();
        }
    }
    Ok(())
}

fn validate_serial(serial: &str) -> Result<(), ProtocolError> {
    if (8..=32).contains(&serial.len()) && serial.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        Ok(())
    } else {
        Err(ProtocolError::Message(format!(
            "Printer serial '{serial}' should be 8 to 32 letters or digits."
        )))
    }
}

fn tls_connect(host: &str, port: u16, lan: bool) -> Result<TlsStream<TcpStream>, ProtocolError> {
    let address = format!("{host}:{port}");
    let tcp =
        TcpStream::connect_timeout(&address.to_socket_addrs_first()?, Duration::from_secs(10))
            .map_err(|error| {
                ProtocolError::io(format!("Could not connect to {host}:{port}"), error)
            })?;
    tcp.set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| {
            ProtocolError::io("Could not set a timeout on the printer connection.", error)
        })?;
    tcp.set_write_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| {
            ProtocolError::io("Could not set a timeout on the printer connection.", error)
        })?;
    let mut builder = TlsConnector::builder();
    if lan {
        // The printer's certificate is self-signed and is not valid for the IP we dial.
        builder.danger_accept_invalid_certs(true);
        builder.danger_accept_invalid_hostnames(true);
    }
    let connector = builder
        .build()
        .map_err(|error| ProtocolError::Message(format!("Could not prepare TLS: {error}")))?;
    connector.connect(host, tcp).map_err(|error| {
        ProtocolError::Message(format!("Could not start TLS with {host}: {error}"))
    })
}

fn set_loop_timeout(stream: &mut TcpStream) -> Result<(), ProtocolError> {
    stream
        .set_read_timeout(Some(Duration::from_millis(300)))
        .map_err(|error| ProtocolError::io("Could not set the printer read timeout.", error))
}

trait FirstAddr {
    fn to_socket_addrs_first(&self) -> Result<std::net::SocketAddr, ProtocolError>;
}

impl FirstAddr for String {
    fn to_socket_addrs_first(&self) -> Result<std::net::SocketAddr, ProtocolError> {
        use std::net::ToSocketAddrs;
        self.to_socket_addrs()
            .map_err(|error| ProtocolError::io(format!("Could not resolve {self}"), error))?
            .next()
            .ok_or_else(|| ProtocolError::Message(format!("Could not resolve {self}.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    fn endpoint() -> MqttEndpoint {
        MqttEndpoint {
            host: "127.0.0.1".into(),
            port: 1883,
            username: "bblp".into(),
            password: "secret-code".into(),
            serial: "ABCDEFGH".into(),
        }
    }

    #[test]
    fn handshake_and_pause_roundtrip_on_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let connect = codec::read_packet(&mut socket).unwrap();
            assert!(
                matches!(connect, Incoming::Other { kind: 1 }),
                "expected CONNECT, got {connect:?}"
            );
            socket.write_all(&[0x20, 0x02, 0x00, 0x00]).unwrap();
            let _subscribe = codec::read_packet(&mut socket).unwrap();
            socket.write_all(&[0x90, 0x03, 0x00, 0x01, 0x00]).unwrap();
            let push = codec::read_packet(&mut socket).unwrap();
            match push {
                Incoming::Publish { payload, .. } => {
                    let text = String::from_utf8_lossy(&payload);
                    assert!(text.contains("pushall"), "{text}");
                }
                other => panic!("expected pushall publish, got {other:?}"),
            }
            let report = br#"{"print":{"gcode_state":"IDLE","mc_percent":0,"nozzle_temper":21}}"#;
            socket
                .write_all(&codec::publish_packet(
                    "device/ABCDEFGH/report",
                    report,
                    None,
                ))
                .unwrap();
            let started = std::time::Instant::now();
            loop {
                if started.elapsed() > Duration::from_secs(5) {
                    panic!("did not receive pause");
                }
                match codec::read_packet(&mut socket) {
                    Ok(Incoming::Publish { payload, .. }) => {
                        let text = String::from_utf8_lossy(&payload);
                        if text.contains("pause") {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(error) if error.is_timeout() => {}
                    Err(error) => panic!("{error}"),
                }
            }
            socket.write_all(&[0x40, 0x02, 0x00, 0x02]).unwrap();
        });

        let mut socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        handshake(&mut socket, &endpoint()).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let client = LanClient::spawn(socket, "ABCDEFGH".into()).unwrap();
        let mut saw = None;
        for _ in 0..30 {
            if let Some(status) = client.status().unwrap() {
                saw = Some(status);
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let status = saw.expect("status");
        assert_eq!(status.gcode_state, "IDLE");
        client.pause().unwrap();
        drop(client);
        server.join().unwrap();
    }

    #[test]
    fn a_bad_access_code_is_reported() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let _ = codec::read_packet(&mut socket);
            socket.write_all(&[0x20, 0x02, 0x00, 0x04]).unwrap();
        });
        let mut socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let error = handshake(&mut socket, &endpoint()).unwrap_err();
        assert!(error.to_string().contains("access code"));
        server.join().unwrap();
    }
}
