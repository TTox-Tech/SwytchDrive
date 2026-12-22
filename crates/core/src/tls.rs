//! One TLS setup for every HTTPS call the core makes itself (Telegram approvals, an agent
//! gateway that is not on this machine): rustls on aws-lc-rs, which offers the hybrid
//! post-quantum key exchange X25519MLKEM768 first and falls back to classical groups only for
//! servers that don't support it. Object storage (OpenDAL, reqwest) already uses the same
//! provider. Swytchcode's own calls go through `swy`, which has its own TLS stack.

use rustls::{ClientConfig, RootCertStore};
use std::sync::{Arc, OnceLock};

/// The key exchange offered first. Telegram and most CDNs accept it today.
pub const PQ_GROUP: &str = "X25519MLKEM768";

/// A client config on aws-lc-rs with its default groups (post-quantum hybrid first).
pub fn client_config(roots: RootCertStore) -> Arc<ClientConfig> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    Arc::new(
        ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("aws-lc-rs supports TLS 1.2 and 1.3")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

fn config() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| client_config(RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() }))
        .clone()
}

/// The same provider for a library that asks for the process default (the updater's downloads).
pub fn use_everywhere() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// A ureq agent builder with this TLS setup. Use it for every HTTPS call instead of `ureq::post`.
pub fn agent() -> ureq::AgentBuilder {
    ureq::AgentBuilder::new().tls_config(config())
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
        let first = config().crypto_provider().kx_groups[0].name();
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
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from_pem_slice(CA).unwrap()).unwrap();
        let body = ureq::AgentBuilder::new()
            .tls_config(client_config(roots))
            .build()
            .get(&format!("https://localhost:{port}/"))
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        assert_eq!(body, "ok");
        assert_eq!(handle.join().unwrap().as_deref(), Some(PQ_GROUP));
    }
}
