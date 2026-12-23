//! One TLS setup for every HTTPS call the core makes itself (Telegram approvals, an agent
//! gateway that is not on this machine): rustls on aws-lc-rs, which offers the hybrid
//! post-quantum key exchange X25519MLKEM768 first and falls back to classical groups only for
//! servers that don't support it. Object storage (OpenDAL, reqwest) already uses the same
//! provider. Swytchcode's own calls go through `swy`, which has its own TLS stack.

use std::sync::Arc;
use ureq::config::ConfigBuilder;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::typestate::AgentScope;

/// The key exchange offered first. Telegram and most CDNs accept it today.
pub const PQ_GROUP: &str = "X25519MLKEM768";

/// TLS on aws-lc-rs with its default groups (post-quantum hybrid first). The provider is named
/// here, so another library's process default can't replace it.
fn config(roots: RootCerts) -> TlsConfig {
    TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .root_certs(roots)
        .build()
}

/// The same provider for a library that asks for the process default (the updater's downloads).
pub fn use_everywhere() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// Settings for a ureq agent with this TLS setup. Use it for every HTTPS call instead of `ureq::post`.
/// No proxy from the environment: ureq 3 would send even calls to 127.0.0.1, and the agent's key
/// with them, through `HTTP_PROXY` (F-236).
pub fn agent() -> ConfigBuilder<AgentScope> {
    ureq::Agent::config_builder().tls_config(config(RootCerts::WebPki)).proxy(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use std::io::{Read, Write};

    const CA: &[u8] = include_bytes!("testdata/tls-test-ca.pem");
    const CERT: &[u8] = include_bytes!("testdata/tls-test-cert.pem");
    // Test-only key for a localhost certificate signed by the test CA above. Trusted nowhere else.
    const KEY: &[u8] = include_bytes!("testdata/tls-test-key.pem");

    #[test]
    fn the_default_setup_offers_the_post_quantum_hybrid_first() {
        let first = rustls::crypto::aws_lc_rs::default_provider().kx_groups[0].name();
        assert_eq!(format!("{first:?}"), PQ_GROUP);
    }

    /// A local server that accepts only X25519MLKEM768: the request goes through, and the
    /// server saw that group. A client without it would fail the handshake.
    #[test]
    fn a_request_negotiates_x25519mlkem768() {
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let pq = provider.kx_groups.iter().copied().filter(|g| format!("{:?}", g.name()) == PQ_GROUP).collect();
        let server = Arc::new(
            rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::CryptoProvider { kx_groups: pq, ..provider }))
                .with_protocol_versions(&[&rustls::version::TLS13])
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(vec![CertificateDer::from_pem_slice(CERT).unwrap()], PrivateKeyDer::from_pem_slice(KEY).unwrap())
                .unwrap(),
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut tcp, _) = listener.accept().unwrap();
            let mut conn = rustls::ServerConnection::new(server).unwrap();
            let mut tls = rustls::Stream::new(&mut conn, &mut tcp);
            let mut buf = [0u8; 2048];
            let _ = tls.read(&mut buf).unwrap();
            tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").unwrap();
            tls.flush().unwrap();
            let group = tls.conn.negotiated_key_exchange_group().map(|g| format!("{:?}", g.name()));
            tls.conn.send_close_notify();
            let _ = tls.flush();
            group
        });
        let ca = ureq::tls::Certificate::from_pem(CA).unwrap();
        let body = agent()
            .tls_config(config(RootCerts::new_with_certs(&[ca])))
            .build()
            .new_agent()
            .get(format!("https://localhost:{port}/"))
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap();
        assert_eq!(body, "ok");
        assert_eq!(handle.join().unwrap().as_deref(), Some(PQ_GROUP));
    }
}
