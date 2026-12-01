use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use luma_core::domain::{LightPort, Rgb};
use rumqttc::{Client, MqttOptions, QoS, TlsConfiguration, Transport};
use rustls::{ClientConfig, RootCertStore};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};

use crate::cloud::{self, Session};
use crate::protocol::{client_id, colour_dps, is_b_series, set_message, set_topic};

// shortcut: cloud round trip is ~100s of ms and the account's rate limit is unknown; drop frames closer than this, latest colour wins on the next frame. Upgrade after measuring.
const MIN_GAP: Duration = Duration::from_millis(250);

/// One MQTT connection per account, shared by all its lamps (the broker keeps only one session per client id).
pub struct Hub {
    client: Client,
}

impl Hub {
    /// Connects to the broker with the account's client certificate. The network thread runs until the app exits.
    /// The client key is embedded from `assets/client_key.pem`.
    pub fn connect(session: &Session, account: &str, cert_dir: &Path) -> Result<Hub, String> {
        let tls = tls_config(cert_dir)?;
        let mut opts = MqttOptions::new(client_id(account), session.mqtt_host.as_str(), session.mqtt_port);
        opts.set_keep_alive(Duration::from_secs(30));
        opts.set_transport(Transport::tls_with_config(TlsConfiguration::Rustls(Arc::new(tls))));
        let (client, mut connection) = Client::new(opts, 16);
        thread::spawn(move || {
            // Back off after each failed connection, so a rejecting broker isn't hammered once a second.
            let mut wait = Duration::from_secs(1);
            for event in connection.iter() {
                match event {
                    Ok(_) => wait = Duration::from_secs(1),
                    Err(e) => {
                        eprintln!("lepro mqtt: {e} (retry in {}s)", wait.as_secs());
                        thread::sleep(wait);
                        wait = (wait * 2).min(Duration::from_secs(60));
                    }
                }
            }
        });
        Ok(Hub { client })
    }

    /// A lamp on this account. Only B-series lamps are supported.
    pub fn lamp(&self, did: &str, series: &str) -> Result<Lamp, String> {
        if !is_b_series(series) {
            return Err(format!("{series} is not a B-series lamp; only B-series is supported"));
        }
        Ok(Lamp { client: self.client.clone(), topic: set_topic(did), last: None, last_sent: None, next_id: 1 })
    }
}

/// The app's client private key, shipped with the official Lepro app and embedded here.
const CLIENT_KEY_PEM: &[u8] = include_bytes!("../assets/client_key.pem");

fn tls_config(cert_dir: &Path) -> Result<ClientConfig, String> {
    let err = |e: &dyn std::fmt::Display| format!("TLS setup: {e}");
    let mut roots = RootCertStore::empty();
    for cert in CertificateDer::pem_file_iter(cert_dir.join("root_ca.pem")).map_err(|e| err(&e))? {
        roots.add(cert.map_err(|e| err(&e))?).map_err(|e| err(&e))?;
    }
    let chain = CertificateDer::pem_file_iter(cert_dir.join("client_cert.pem"))
        .map_err(|e| err(&e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| err(&e))?;
    let key = PrivateKeyDer::from_pem_slice(CLIENT_KEY_PEM).map_err(|e| err(&e))?;
    // Name the provider: with both ring and aws-lc-rs compiled in, rustls cannot pick one by itself.
    ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| err(&e))?
        .with_root_certificates(roots)
        .with_client_auth_cert(chain, key)
        .map_err(|e| err(&e))
}

/// A Lepro B-series lamp driven through the cloud as one whole-light segment.
pub struct Lamp {
    client: Client,
    topic: String,
    last: Option<Rgb>,
    last_sent: Option<Instant>,
    next_id: u32,
}

impl LightPort for Lamp {
    fn segments(&self) -> usize {
        1
    }

    /// Uses the first colour; this lamp has one colour for the whole light.
    fn show(&mut self, colors: &[Rgb]) -> Result<(), String> {
        let c = *colors.first().ok_or("no color given")?;
        if self.last == Some(c) || self.last_sent.is_some_and(|t| t.elapsed() < MIN_GAP) {
            return Ok(());
        }
        let msg = set_message(self.next_id, cloud::unix_secs(), colour_dps(c));
        self.next_id = self.next_id.wrapping_add(1);
        self.client.try_publish(&self.topic, QoS::AtMostOnce, false, msg).map_err(|e| e.to_string())?;
        self.last = Some(c);
        self.last_sent = Some(Instant::now());
        Ok(())
    }

    fn close(&mut self) -> Result<(), String> {
        Ok(())
    }
}
