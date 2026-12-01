//! Lepro cloud REST: login, profile (MQTT details and certificates), and the device list.
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::protocol::{is_b_series, mac_for};

#[derive(Clone)]
pub struct Session {
    host: String,
    token: String,
    pub mqtt_host: String,
    pub mqtt_port: u16,
}

pub struct Device {
    pub did: String,
    pub name: String,
    pub series: String,
}

pub fn unix_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn api_host(region: &str) -> Result<&'static str, String> {
    match region {
        "na" => Ok("api-na-iot.lepro.com"),
        "eu" => Ok("api-eu-iot.lepro.com"),
        "fe" => Ok("api-fe-iot.lepro.com"),
        other => Err(format!("unknown Lepro region '{other}' (use na, eu or fe)")),
    }
}

/// Headers the official app sends on every request.
fn app_headers(token: Option<&str>) -> Vec<(&'static str, String)> {
    let mut h = vec![
        ("App-Version", "1.0.9.202".to_string()),
        ("Device-Model", "lepro-py".to_string()),
        ("Device-System", "custom".to_string()),
        ("GMT", "+0".to_string()),
        ("Platform", "2".to_string()),
        ("User-Agent", "LE/1.0.9.202 (lepro-py)".to_string()),
    ];
    if let Some(t) = token {
        h.push(("Authorization", format!("Bearer {t}")));
    }
    h
}

type Reply = ureq::http::Response<ureq::Body>;

fn app_get(url: &str, token: Option<&str>) -> Result<Reply, ureq::Error> {
    let mut req = ureq::get(url);
    for (k, v) in app_headers(token) {
        req = req.header(k, v);
    }
    req.call()
}

fn app_post(url: &str, body: &Value) -> Result<Reply, ureq::Error> {
    let mut req = ureq::post(url).header("Content-Type", "application/json");
    for (k, v) in app_headers(None) {
        req = req.header(k, v);
    }
    req.send_json(body)
}

/// Parses an API reply: HTTP 200 and `code == 0` are success; anything else is reported with its code.
fn api_data(mut resp: ureq::http::Response<ureq::Body>) -> Result<Value, String> {
    let status = resp.status();
    let body: Value = resp.body_mut().read_json().map_err(|e| format!("bad reply: {e}"))?;
    if status != 200 || body["code"] != 0 {
        return Err(format!("Lepro API error: HTTP {status}, code {}", body["code"]));
    }
    Ok(body["data"].clone())
}

pub fn login(account: &str, password: &str, region: &str) -> Result<Session, String> {
    let host = api_host(region)?.to_string();
    let ts = unix_secs();
    let body = json!({
        "platform": "2",
        "account": account,
        "password": password,
        "mac": mac_for(account),
        "timestamp": ts.to_string(),
        "language": "en",
        "fcmToken": "",
    });
    let data = api_data(app_post(&format!("https://{host}/user/login"), &body).map_err(|e| e.to_string())?)?;
    let token = data["token"].as_str().ok_or("login reply has no token")?.to_string();

    let profile = get(&host, &token, "/user/profile")?;
    let mqtt = &profile["mqtt"];
    let mqtt_host = mqtt["host"].as_str().ok_or("profile has no MQTT host")?.to_string();
    let mqtt_port = match &mqtt["port"] {
        Value::Number(n) => n.as_u64().unwrap_or(0) as u16,
        Value::String(s) => s.parse().unwrap_or(0),
        _ => 0,
    };
    Ok(Session { host, token, mqtt_host, mqtt_port })
}

fn get(host: &str, token: &str, path: &str) -> Result<Value, String> {
    api_data(app_get(&format!("https://{host}{path}"), Some(token)).map_err(|e| e.to_string())?)
}

/// Downloads the broker's CA certificate and our client certificate into `cert_dir`.
pub fn fetch_certs(session: &Session, cert_dir: &Path) -> Result<(), String> {
    let profile = get(&session.host, &session.token, "/user/profile")?;
    fs::create_dir_all(cert_dir).map_err(|e| e.to_string())?;
    for (key, file) in [("root", "root_ca.pem"), ("cert", "client_cert.pem")] {
        let url = profile["mqtt"][key].as_str().ok_or_else(|| format!("profile has no {key} URL"))?;
        let bytes = app_get(url, Some(&session.token))
            .map_err(|e| e.to_string())?
            .into_body()
            .read_to_vec()
            .map_err(|e| e.to_string())?;
        fs::write(cert_dir.join(file), bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Every device on every family of the account.
pub fn devices(session: &Session) -> Result<Vec<Device>, String> {
    let ts = unix_secs();
    let families = get(&session.host, &session.token, &format!("/family/list/timestamp/{ts}"))?;
    let mut out = Vec::new();
    for fam in families["list"].as_array().into_iter().flatten() {
        let fid = fam["fid"].as_str().map(str::to_string).unwrap_or_else(|| fam["fid"].to_string());
        let list = get(&session.host, &session.token, &format!("/v3/device/list/fid/{fid}/timestamp/{ts}"))?;
        for d in list["list"].as_array().into_iter().flatten() {
            out.push(Device {
                did: d["did"].as_str().unwrap_or_default().to_string(),
                name: d["name"].as_str().unwrap_or_default().to_string(),
                series: d["series"].as_str().unwrap_or_default().to_string(),
            });
        }
    }
    Ok(out)
}

/// Fails unless the lamp is a B-series model this crate can drive.
pub fn check_supported(dev: &Device) -> Result<(), String> {
    if is_b_series(&dev.series) {
        Ok(())
    } else {
        Err(format!("{} ({}) is not a B-series lamp; only B-series is supported", dev.name, dev.series))
    }
}
