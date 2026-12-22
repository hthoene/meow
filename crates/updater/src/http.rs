use std::{io, ops::Range, sync::Arc, time::Duration};

use rustls::crypto::ring;
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig},
};

use crate::{
    error::Error,
    transport::{Body, Transport},
};

const PATIENCE: Duration = Duration::from_secs(30);

/// Loads releases from a folder on a web server. Any server for plain files will do.
#[derive(Debug)]
pub struct HttpTransport {
    agent: Agent,
    address: String,
}

impl HttpTransport {
    /// Uses the proxy and the certificates of the system.
    #[expect(
        deprecated,
        reason = "releases are public and signed, so the connection hides nothing worth recording"
    )]
    pub fn new(address: &str) -> Self {
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(ring::default_provider()))
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .https_only(address.starts_with("https:"))
            .user_agent("Meow")
            .timeout_connect(Some(PATIENCE))
            .timeout_recv_response(Some(PATIENCE))
            .timeout_per_read(Some(PATIENCE))
            .build()
            .new_agent();
        Self {
            agent,
            address: address.trim_end_matches('/').to_owned(),
        }
    }
}

impl Transport for HttpTransport {
    fn get(&self, path: &str, bytes: Option<Range<u64>>) -> Result<Body, Error> {
        let mut request = self.agent.get(format!("{}/{path}", self.address));
        let start = bytes.as_ref().map_or(0, |bytes| bytes.start);
        if let Some(Range { start, end }) = bytes {
            request = request.header("Range", format!("bytes={start}-{}", end.saturating_sub(1)));
        }
        let response = request.call().map_err(|error| match error {
            ureq::Error::StatusCode(status) => Error::Status(status),
            error => Error::Connection(io::Error::other(error)),
        })?;
        let is_part = response.status() == 206;
        Ok(Body {
            offset_bytes: if is_part { start } else { 0 },
            content: Box::new(response.into_body().into_reader()),
        })
    }
}
