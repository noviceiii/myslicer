use std::time::Duration;

use serde_json::Value;

use crate::error::ProtocolError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Us,
    Eu,
    Cn,
}

impl Region {
    pub fn parse(text: &str) -> Result<Self, ProtocolError> {
        match text.trim().to_ascii_lowercase().as_str() {
            "us" => Ok(Self::Us),
            "eu" => Ok(Self::Eu),
            "cn" => Ok(Self::Cn),
            other => Err(ProtocolError::Message(format!(
                "Unknown Bambu region '{other}'. Use us, eu, or cn."
            ))),
        }
    }

    pub fn api_base(self) -> &'static str {
        match self {
            // EU accounts use the global API host. The EU MQTT broker is separate.
            Self::Us | Self::Eu => "https://api.bambulab.com",
            Self::Cn => "https://api.bambulab.cn",
        }
    }

    pub fn mqtt_host(self) -> &'static str {
        match self {
            Self::Us => "us.mqtt.bambulab.com",
            Self::Eu => "eu.mqtt.bambulab.com",
            Self::Cn => "cn.mqtt.bambulab.com",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SignedIn {
    pub access_token: String,
    pub expires_in: Option<u64>,
    pub uid: String,
}

#[derive(Clone)]
pub struct CloudDevice {
    pub serial: String,
    pub name: String,
    pub online: bool,
    pub model: String,
    pub access_code: String,
}

impl std::fmt::Debug for CloudDevice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CloudDevice")
            .field("serial", &self.serial)
            .field("name", &self.name)
            .field("online", &self.online)
            .field("model", &self.model)
            .field("access_code", &"••••")
            .finish()
    }
}

pub struct HttpReply {
    pub status: u16,
    pub body: String,
}

pub trait CloudHttp {
    fn request(
        &self,
        method: &str,
        url: &str,
        bearer: Option<&str>,
        body: Option<&str>,
    ) -> Result<HttpReply, ProtocolError>;
}

pub struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(20))
            .redirects(0)
            .build();
        Self { agent }
    }
}

impl Default for UreqHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl CloudHttp for UreqHttp {
    fn request(
        &self,
        method: &str,
        url: &str,
        bearer: Option<&str>,
        body: Option<&str>,
    ) -> Result<HttpReply, ProtocolError> {
        let mut request = self
            .agent
            .request(method, url)
            .set("User-Agent", "MySlicer/0.1.1")
            .set("Accept", "application/json");
        if let Some(token) = bearer {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let result = if let Some(body) = body {
            request
                .set("Content-Type", "application/json")
                .send_string(body)
        } else {
            request.call()
        };
        match result {
            Ok(response) => {
                let status = response.status();
                let body = response.into_string().map_err(|error| {
                    ProtocolError::Message(format!(
                        "Could not read the Bambu Cloud response: {error}"
                    ))
                })?;
                Ok(HttpReply { status, body })
            }
            Err(ureq::Error::Status(status, response)) => {
                let body = response.into_string().unwrap_or_default();
                Ok(HttpReply { status, body })
            }
            Err(error) => Err(ProtocolError::Message(format!(
                "Could not reach Bambu Cloud: {error}"
            ))),
        }
    }
}

#[derive(Debug)]
pub enum LoginOutcome {
    SignedIn(SignedIn),
    CodeSent,
    Authenticator { tfa_key: String },
}

pub fn login_password(
    http: &impl CloudHttp,
    region: Region,
    account: &str,
    password: &str,
) -> Result<LoginOutcome, ProtocolError> {
    let url = format!("{}/v1/user-service/user/login", region.api_base());
    let body = serde_json::json!({
        "account": account,
        "password": password,
        "apiError": ""
    })
    .to_string();
    let reply = http.request("POST", &url, None, Some(&body))?;
    let value = parse_body(&reply)?;
    if let Some(outcome) = token_outcome(http, region, &value)? {
        return Ok(outcome);
    }
    match value.get("loginType").and_then(Value::as_str).unwrap_or("") {
        "verifyCode" => {
            let send = format!("{}/v1/user-service/user/sendemail/code", region.api_base());
            let email_body = serde_json::json!({"email": account, "type": "codeLogin"}).to_string();
            let sent = http.request("POST", &send, None, Some(&email_body))?;
            if sent.status >= 400 {
                return Err(cloud_error(&sent));
            }
            Ok(LoginOutcome::CodeSent)
        }
        "tfa" => {
            let tfa_key = value
                .get("tfaKey")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if tfa_key.is_empty() {
                return Err(ProtocolError::Message(
                    "Bambu Cloud asked for an authenticator code but did not return a challenge."
                        .into(),
                ));
            }
            Ok(LoginOutcome::Authenticator { tfa_key })
        }
        _ => Err(cloud_error(&reply)),
    }
}

pub fn login_code(
    http: &impl CloudHttp,
    region: Region,
    account: &str,
    code: &str,
) -> Result<SignedIn, ProtocolError> {
    let url = format!("{}/v1/user-service/user/login", region.api_base());
    let body = serde_json::json!({"account": account, "code": code}).to_string();
    let reply = http.request("POST", &url, None, Some(&body))?;
    let value = parse_body(&reply)?;
    match token_outcome(http, region, &value)? {
        Some(LoginOutcome::SignedIn(session)) => Ok(session),
        Some(LoginOutcome::CodeSent) | Some(LoginOutcome::Authenticator { .. }) | None => {
            Err(cloud_error(&reply))
        }
    }
}

pub fn login_tfa(
    http: &impl CloudHttp,
    region: Region,
    tfa_key: &str,
    code: &str,
) -> Result<SignedIn, ProtocolError> {
    let url = format!("{}/v1/user-service/user/tfa/login", region.api_base());
    let body = serde_json::json!({ "tfaKey": tfa_key, "tfaCode": code }).to_string();
    let reply = http.request("POST", &url, None, Some(&body))?;
    let value = parse_body(&reply)?;
    match token_outcome(http, region, &value)? {
        Some(LoginOutcome::SignedIn(session)) => Ok(session),
        _ => Err(cloud_error(&reply)),
    }
}

pub fn devices(
    http: &impl CloudHttp,
    region: Region,
    token: &str,
) -> Result<Vec<CloudDevice>, ProtocolError> {
    let url = format!("{}/v1/iot-service/api/user/bind", region.api_base());
    let reply = http.request("GET", &url, Some(token), None)?;
    let value = parse_body(&reply)?;
    if reply.status >= 400 {
        return Err(cloud_error(&reply));
    }
    let Some(list) = value.get("devices").and_then(Value::as_array) else {
        return Err(ProtocolError::Message(
            "Bambu Cloud did not return a device list.".into(),
        ));
    };
    let mut devices = Vec::new();
    for device in list {
        let Some(serial) = device.get("dev_id").and_then(Value::as_str) else {
            continue;
        };
        let serial = serial.trim().to_string();
        if serial.is_empty() {
            continue;
        }
        devices.push(CloudDevice {
            serial,
            name: device
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Printer")
                .trim()
                .to_string(),
            online: device
                .get("online")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            model: device
                .get("dev_product_name")
                .or_else(|| device.get("dev_model_name"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string(),
            access_code: device
                .get("dev_access_code")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string(),
        });
    }
    Ok(devices)
}

fn token_outcome(
    http: &impl CloudHttp,
    region: Region,
    value: &Value,
) -> Result<Option<LoginOutcome>, ProtocolError> {
    let token = value
        .get("accessToken")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if token.is_empty() {
        return Ok(None);
    }
    let uid = fetch_uid(http, region, token)?;
    let expires_in = value.get("expiresIn").and_then(Value::as_u64);
    Ok(Some(LoginOutcome::SignedIn(SignedIn {
        access_token: token.to_string(),
        expires_in,
        uid,
    })))
}

fn fetch_uid(http: &impl CloudHttp, region: Region, token: &str) -> Result<String, ProtocolError> {
    let url = format!("{}/v1/design-user-service/my/preference", region.api_base());
    let reply = http.request("GET", &url, Some(token), None)?;
    let value = parse_body(&reply)?;
    if reply.status >= 400 {
        return Err(cloud_error(&reply));
    }
    let uid = match value.get("uid") {
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::String(text)) => text.trim().to_string(),
        _ => String::new(),
    };
    if uid.is_empty() || !uid.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(ProtocolError::Message(
            "Bambu Cloud did not return a numeric user id, so cloud status cannot connect.".into(),
        ));
    }
    Ok(uid)
}

fn parse_body(reply: &HttpReply) -> Result<Value, ProtocolError> {
    if reply.body.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&reply.body).map_err(|error| {
        ProtocolError::Message(format!(
            "Bambu Cloud returned a response that is not JSON ({error})."
        ))
    })
}

fn cloud_error(reply: &HttpReply) -> ProtocolError {
    let value: Value = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
    let detail = value
        .get("message")
        .or_else(|| value.get("error"))
        .and_then(Value::as_str)
        .unwrap_or("Bambu Cloud refused the request.");
    ProtocolError::Message(format!(
        "Bambu Cloud returned HTTP {}: {detail}",
        reply.status
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Script {
        replies: Mutex<Vec<HttpReply>>,
        seen: Mutex<Vec<(String, String)>>,
    }

    impl CloudHttp for Script {
        fn request(
            &self,
            method: &str,
            url: &str,
            _bearer: Option<&str>,
            body: Option<&str>,
        ) -> Result<HttpReply, ProtocolError> {
            self.seen
                .lock()
                .expect("script lock")
                .push((format!("{method} {url}"), body.unwrap_or("").to_string()));
            self.replies
                .lock()
                .expect("script lock")
                .pop()
                .ok_or_else(|| ProtocolError::Message("no scripted reply".into()))
        }
    }

    #[test]
    fn password_login_sends_a_code_when_asked() {
        let script = Script {
            replies: Mutex::new(vec![
                HttpReply {
                    status: 200,
                    body: r#"{"message":"ok"}"#.into(),
                },
                HttpReply {
                    status: 200,
                    body: r#"{"loginType":"verifyCode","accessToken":""}"#.into(),
                },
            ]),
            seen: Mutex::new(Vec::new()),
        };
        let outcome = login_password(&script, Region::Us, "a@b.c", "s3cret").unwrap();
        assert!(matches!(outcome, LoginOutcome::CodeSent));
        let seen = script.seen.lock().unwrap();
        assert!(seen[0].0.contains("/v1/user-service/user/login"));
        assert!(seen[0].1.contains("s3cret"));
        assert!(seen[1].0.contains("sendemail/code"));
    }

    #[test]
    fn device_list_trims_the_access_code_newline() {
        let script = Script {
            replies: Mutex::new(vec![HttpReply {
                status: 200,
                body: r#"{"devices":[{"dev_id":"ABC12345","name":"X2D","online":true,"dev_product_name":"X2D","dev_access_code":"ZXCV1234\n"}]}"#.into(),
            }]),
            seen: Mutex::new(Vec::new()),
        };
        let list = devices(&script, Region::Eu, "token").unwrap();
        assert_eq!(list[0].access_code, "ZXCV1234");
        assert_eq!(list[0].model, "X2D");
        assert!(!format!("{:?}", list[0]).contains("ZXCV1234"));
    }

    #[test]
    fn authenticator_login_sends_the_challenge_and_code() {
        let script = Script {
            replies: Mutex::new(vec![
                HttpReply {
                    status: 200,
                    body: r#"{"uid":"42"}"#.into(),
                },
                HttpReply {
                    status: 200,
                    body: r#"{"accessToken":"tok","expiresIn":10}"#.into(),
                },
                HttpReply {
                    status: 200,
                    body: r#"{"loginType":"tfa","tfaKey":"challenge","accessToken":""}"#.into(),
                },
            ]),
            seen: Mutex::new(Vec::new()),
        };
        let outcome = login_password(&script, Region::Us, "a@b.c", "s3cret").unwrap();
        match outcome {
            LoginOutcome::Authenticator { tfa_key } => assert_eq!(tfa_key, "challenge"),
            other => panic!("unexpected {other:?}"),
        }
        let session = login_tfa(&script, Region::Us, "challenge", "123456").unwrap();
        assert_eq!(session.uid, "42");
        let seen = script.seen.lock().unwrap();
        assert!(seen
            .iter()
            .any(|(url, body)| url.contains("tfa/login") && body.contains("123456")));
        assert!(!seen[0].1.contains("123456") || seen[0].0.contains("tfa"));
    }

    #[test]
    fn a_refusal_does_not_include_the_password() {
        let script = Script {
            replies: Mutex::new(vec![HttpReply {
                status: 401,
                body: r#"{"message":"login failed"}"#.into(),
            }]),
            seen: Mutex::new(Vec::new()),
        };
        let error = login_password(&script, Region::Cn, "a@b.c", "s3cret").unwrap_err();
        assert!(error.to_string().contains("401"));
        assert!(!error.to_string().contains("s3cret"));
    }
}
