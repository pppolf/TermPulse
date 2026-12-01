use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

use crate::error::CoreError;

const MAX_HTTP_RESPONSE_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyKind {
    Socks5,
    Http,
}

/// Non-sensitive proxy metadata stored in `hosts.proxy_json`.
/// Proxy passwords are NEVER stored here; they live exclusively in `SecretStore`
/// under key `proxy:{host_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyConfig {
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub has_password: bool,
}

impl ProxyConfig {
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.host.trim().is_empty() {
            return Err(CoreError::InvalidArgument(
                "proxy host cannot be empty".into(),
            ));
        }
        if self.port == 0 {
            return Err(CoreError::InvalidArgument(
                "proxy port must be 1..=65535".into(),
            ));
        }
        Ok(())
    }
}

/// Runtime proxy configuration with optional zeroizing password resolved from `SecretStore`.
#[derive(Debug, Clone)]
pub struct ResolvedProxy {
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<Zeroizing<String>>,
}

/// Opens a TCP tunnel to `(target_host, target_port)` through a SOCKS5 (RFC 1928/1929)
/// or HTTP/1.1 CONNECT proxy server.
pub async fn connect_via_proxy(
    proxy: &ResolvedProxy,
    target_host: &str,
    target_port: u16,
) -> Result<TcpStream, CoreError> {
    if proxy.host.trim().is_empty() || proxy.port == 0 {
        return Err(CoreError::InvalidArgument(
            "invalid proxy host or port".into(),
        ));
    }

    let mut stream = TcpStream::connect((proxy.host.as_str(), proxy.port))
        .await
        .map_err(|e| {
            CoreError::ConnectionFailed(format!(
                "failed to reach proxy {}:{}: {e}",
                proxy.host, proxy.port
            ))
        })?;
    let _ = stream.set_nodelay(true);

    match proxy.kind {
        ProxyKind::Socks5 => {
            handshake_socks5(&mut stream, proxy, target_host, target_port).await?;
        }
        ProxyKind::Http => {
            handshake_http_connect(&mut stream, proxy, target_host, target_port).await?;
        }
    }

    Ok(stream)
}

async fn handshake_socks5(
    stream: &mut TcpStream,
    proxy: &ResolvedProxy,
    target_host: &str,
    target_port: u16,
) -> Result<(), CoreError> {
    let has_user = proxy
        .username
        .as_deref()
        .is_some_and(|u| !u.is_empty());

    // 1. Greeting: offer No-Auth (0x00), plus Username/Password (0x02) when configured.
    if has_user {
        stream.write_all(&[0x05, 0x02, 0x00, 0x02]).await?;
    } else {
        stream.write_all(&[0x05, 0x01, 0x00]).await?;
    }

    let mut method_reply = [0u8; 2];
    stream.read_exact(&mut method_reply).await?;
    if method_reply[0] != 0x05 {
        return Err(CoreError::ConnectionFailed(format!(
            "unexpected SOCKS version from proxy: {}",
            method_reply[0]
        )));
    }

    match method_reply[1] {
        0x00 => {}
        0x02 => {
            let user = proxy.username.as_deref().unwrap_or("");
            let pass = proxy
                .password
                .as_ref()
                .map(|p| p.as_str())
                .unwrap_or("");
            let u_bytes = user.as_bytes();
            let p_bytes = pass.as_bytes();
            if u_bytes.len() > 255 || p_bytes.len() > 255 {
                return Err(CoreError::InvalidArgument(
                    "SOCKS5 username/password exceeds 255 bytes".into(),
                ));
            }
            let mut auth_buf = Zeroizing::new(Vec::with_capacity(3 + u_bytes.len() + p_bytes.len()));
            auth_buf.push(0x01);
            auth_buf.push(u_bytes.len() as u8);
            auth_buf.extend_from_slice(u_bytes);
            auth_buf.push(p_bytes.len() as u8);
            auth_buf.extend_from_slice(p_bytes);
            stream.write_all(&auth_buf).await?;

            let mut auth_reply = [0u8; 2];
            stream.read_exact(&mut auth_reply).await?;
            if auth_reply[0] != 0x01 || auth_reply[1] != 0x00 {
                return Err(CoreError::AuthenticationFailed(
                    "SOCKS5 proxy rejected username/password".into(),
                ));
            }
        }
        0xFF => {
            return Err(CoreError::AuthenticationFailed(
                "SOCKS5 proxy has no acceptable authentication method".into(),
            ));
        }
        other => {
            return Err(CoreError::ConnectionFailed(format!(
                "unsupported SOCKS5 auth method: {other:#x}"
            )));
        }
    }

    // 2. CONNECT command
    let mut req = Vec::with_capacity(7 + target_host.len());
    req.extend_from_slice(&[0x05, 0x01, 0x00]);
    if let Ok(ip) = target_host.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(v4) => {
                req.push(0x01);
                req.extend_from_slice(&v4.octets());
            }
            IpAddr::V6(v6) => {
                req.push(0x04);
                req.extend_from_slice(&v6.octets());
            }
        }
    } else {
        let host_bytes = target_host.as_bytes();
        if host_bytes.len() > 255 {
            return Err(CoreError::InvalidArgument(
                "target hostname exceeds SOCKS5 255-byte limit".into(),
            ));
        }
        req.push(0x03);
        req.push(host_bytes.len() as u8);
        req.extend_from_slice(host_bytes);
    }
    req.extend_from_slice(&target_port.to_be_bytes());
    stream.write_all(&req).await?;

    // 3. Read reply header + bound address so stream is aligned cleanly on SSH banner
    let mut header = [0u8; 4];
    stream.read_exact(&mut header).await?;
    if header[0] != 0x05 {
        return Err(CoreError::ConnectionFailed(
            "invalid SOCKS5 CONNECT reply version".into(),
        ));
    }
    if header[1] != 0x00 {
        return Err(CoreError::ConnectionFailed(format!(
            "SOCKS5 proxy refused tunnel to {target_host}:{target_port}: {}",
            socks5_reply_reason(header[1])
        )));
    }

    match header[3] {
        0x01 => {
            let mut drain = [0u8; 6];
            stream.read_exact(&mut drain).await?;
        }
        0x04 => {
            let mut drain = [0u8; 18];
            stream.read_exact(&mut drain).await?;
        }
        0x03 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).await?;
            let mut drain = vec![0u8; usize::from(len[0]) + 2];
            stream.read_exact(&mut drain).await?;
        }
        other => {
            return Err(CoreError::ConnectionFailed(format!(
                "invalid SOCKS5 reply address type: {other:#x}"
            )));
        }
    }

    Ok(())
}

fn socks5_reply_reason(code: u8) -> &'static str {
    match code {
        0x01 => "general SOCKS server failure",
        0x02 => "connection not allowed by ruleset",
        0x03 => "network unreachable",
        0x04 => "host unreachable",
        0x05 => "connection refused",
        0x06 => "TTL expired",
        0x07 => "command not supported",
        0x08 => "address type not supported",
        _ => "unknown SOCKS5 error",
    }
}

async fn handshake_http_connect(
    stream: &mut TcpStream,
    proxy: &ResolvedProxy,
    target_host: &str,
    target_port: u16,
) -> Result<(), CoreError> {
    let authority = if target_host.contains(':') && !target_host.starts_with('[') {
        format!("[{target_host}]:{target_port}")
    } else {
        format!("{target_host}:{target_port}")
    };

    let mut req = Zeroizing::new(format!(
        "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nProxy-Connection: Keep-Alive\r\n"
    ));

    if let Some(user) = proxy.username.as_deref().filter(|u| !u.is_empty()) {
        let pass = proxy
            .password
            .as_ref()
            .map(|p| p.as_str())
            .unwrap_or("");
        let creds = Zeroizing::new(format!("{user}:{pass}"));
        let encoded = Zeroizing::new(BASE64.encode(creds.as_bytes()));
        req.push_str("Proxy-Authorization: Basic ");
        req.push_str(encoded.as_str());
        req.push_str("\r\n");
    }
    req.push_str("\r\n");

    stream.write_all(req.as_bytes()).await?;

    // Read byte-by-byte until CRLFCRLF so we never consume bytes from the subsequent SSH stream.
    let mut response = Vec::with_capacity(256);
    let mut byte = [0u8; 1];
    loop {
        stream.read_exact(&mut byte).await?;
        response.push(byte[0]);
        if response.len() >= 4 && &response[response.len() - 4..] == b"\r\n\r\n" {
            break;
        }
        if response.len() >= MAX_HTTP_RESPONSE_BYTES {
            return Err(CoreError::ConnectionFailed(
                "HTTP proxy response headers exceeded 16 KB limit".into(),
            ));
        }
    }

    let text = String::from_utf8_lossy(&response);
    let status_line = text.lines().next().unwrap_or("").trim();
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok());

    match status_code {
        Some(200) => Ok(()),
        Some(407) => Err(CoreError::AuthenticationFailed(
            "HTTP proxy requires valid authentication (407)".into(),
        )),
        Some(code) => Err(CoreError::ConnectionFailed(format!(
            "HTTP proxy CONNECT failed with status {code} ({status_line})"
        ))),
        None => Err(CoreError::ConnectionFailed(format!(
            "malformed HTTP proxy response: {status_line}"
        ))),
    }
}

/// Parses a client-side SOCKS5 CONNECT request on an accepted local socket (used for `-D` dynamic
/// port forwarding). Supports IPv4, IPv6, and domain targets with No-Auth (`0x00`).
pub(crate) async fn accept_socks5_dynamic_connect(
    stream: &mut TcpStream,
) -> Result<(String, u16), CoreError> {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).await?;
    if head[0] != 0x05 {
        return Err(CoreError::ConnectionFailed(
            "dynamic forward only supports SOCKS5 clients".into(),
        ));
    }
    let nmethods = usize::from(head[1]);
    let mut methods = vec![0u8; nmethods];
    stream.read_exact(&mut methods).await?;

    if !methods.contains(&0x00) {
        let _ = stream.write_all(&[0x05, 0xFF]).await;
        return Err(CoreError::AuthenticationFailed(
            "SOCKS5 client did not offer no-auth method".into(),
        ));
    }
    stream.write_all(&[0x05, 0x00]).await?;

    let mut req_head = [0u8; 4];
    stream.read_exact(&mut req_head).await?;
    if req_head[0] != 0x05 {
        return Err(CoreError::ConnectionFailed(
            "invalid SOCKS5 request version".into(),
        ));
    }
    if req_head[1] != 0x01 {
        let _ = stream
            .write_all(&[0x05, 0x07, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
            .await;
        return Err(CoreError::ConnectionFailed(
            "SOCKS5 dynamic forward only supports CONNECT command".into(),
        ));
    }

    let target_host = match req_head[3] {
        0x01 => {
            let mut octets = [0u8; 4];
            stream.read_exact(&mut octets).await?;
            Ipv4Addr::from(octets).to_string()
        }
        0x03 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).await?;
            let mut host_bytes = vec![0u8; usize::from(len[0])];
            stream.read_exact(&mut host_bytes).await?;
            String::from_utf8(host_bytes)
                .map_err(|_| CoreError::InvalidArgument("non-UTF8 SOCKS5 domain".into()))?
        }
        0x04 => {
            let mut octets = [0u8; 16];
            stream.read_exact(&mut octets).await?;
            Ipv6Addr::from(octets).to_string()
        }
        _ => {
            let _ = stream
                .write_all(&[0x05, 0x08, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await;
            return Err(CoreError::ConnectionFailed(
                "unsupported SOCKS5 address type".into(),
            ));
        }
    };

    let mut port_bytes = [0u8; 2];
    stream.read_exact(&mut port_bytes).await?;
    let target_port = u16::from_be_bytes(port_bytes);

    Ok((target_host, target_port))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn socks5_proxy_with_auth_and_banner_passthrough() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut greeting = [0u8; 4];
            sock.read_exact(&mut greeting).await.unwrap();
            assert_eq!(greeting, [0x05, 0x02, 0x00, 0x02]);
            // Demand username/password auth
            sock.write_all(&[0x05, 0x02]).await.unwrap();

            let mut v_u = [0u8; 2];
            sock.read_exact(&mut v_u).await.unwrap();
            let mut user = vec![0u8; usize::from(v_u[1])];
            sock.read_exact(&mut user).await.unwrap();
            let mut p_len = [0u8; 1];
            sock.read_exact(&mut p_len).await.unwrap();
            let mut pass = vec![0u8; usize::from(p_len[0])];
            sock.read_exact(&mut pass).await.unwrap();
            assert_eq!(user, b"alice");
            assert_eq!(pass, b"s3cr3t");
            sock.write_all(&[0x01, 0x00]).await.unwrap();

            // Read CONNECT to domain "db.internal":2222
            let mut head = [0u8; 4];
            sock.read_exact(&mut head).await.unwrap();
            assert_eq!(head, [0x05, 0x01, 0x00, 0x03]);
            let mut dlen = [0u8; 1];
            sock.read_exact(&mut dlen).await.unwrap();
            let mut dom = vec![0u8; usize::from(dlen[0])];
            sock.read_exact(&mut dom).await.unwrap();
            let mut port = [0u8; 2];
            sock.read_exact(&mut port).await.unwrap();
            assert_eq!(dom, b"db.internal");
            assert_eq!(u16::from_be_bytes(port), 2222);

            // Reply OK + immediately send SSH banner to verify no over-read
            sock.write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
                .await
                .unwrap();
            sock.write_all(b"SSH-2.0-Mock\r\n").await.unwrap();
        });

        let proxy = ResolvedProxy {
            kind: ProxyKind::Socks5,
            host: "127.0.0.1".into(),
            port: addr.port(),
            username: Some("alice".into()),
            password: Some(Zeroizing::new("s3cr3t".into())),
        };
        let mut tun = connect_via_proxy(&proxy, "db.internal", 2222).await.unwrap();
        let mut banner = [0u8; 14];
        tun.read_exact(&mut banner).await.unwrap();
        assert_eq!(&banner, b"SSH-2.0-Mock\r\n");
        server.await.unwrap();
    }

    #[tokio::test]
    async fn http_connect_proxy_auth_and_407_handling() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            // Connection 1: valid Basic auth -> 200
            let (mut s1, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 512];
            let n = s1.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.starts_with("CONNECT 10.0.0.5:22 HTTP/1.1\r\n"));
            let expected_auth = format!("Basic {}", BASE64.encode(b"ops:pass123"));
            assert!(req.contains(&expected_auth));
            s1.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\nSSH-2.0-HTTP\r\n")
                .await
                .unwrap();

            // Connection 2: 407 Proxy Authentication Required
            let (mut s2, _) = listener.accept().await.unwrap();
            let _ = s2.read(&mut buf).await.unwrap();
            s2.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
                .await
                .unwrap();
        });

        let proxy_ok = ResolvedProxy {
            kind: ProxyKind::Http,
            host: "127.0.0.1".into(),
            port: addr.port(),
            username: Some("ops".into()),
            password: Some(Zeroizing::new("pass123".into())),
        };
        let mut tun = connect_via_proxy(&proxy_ok, "10.0.0.5", 22).await.unwrap();
        let mut banner = [0u8; 14];
        tun.read_exact(&mut banner).await.unwrap();
        assert_eq!(&banner, b"SSH-2.0-HTTP\r\n");

        let proxy_bad = ResolvedProxy {
            kind: ProxyKind::Http,
            host: "127.0.0.1".into(),
            port: addr.port(),
            username: None,
            password: None,
        };
        let err = connect_via_proxy(&proxy_bad, "10.0.0.5", 22)
            .await
            .unwrap_err();
        assert!(matches!(err, CoreError::AuthenticationFailed(_)));

        server.await.unwrap();
    }

    #[tokio::test]
    async fn accept_socks5_dynamic_parses_domain_and_ipv4() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let client = tokio::spawn(async move {
            let mut s = TcpStream::connect(addr).await.unwrap();
            s.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
            let mut m = [0u8; 2];
            s.read_exact(&mut m).await.unwrap();
            assert_eq!(m, [0x05, 0x00]);
            let mut req = vec![0x05, 0x01, 0x00, 0x03, 11];
            req.extend_from_slice(b"example.com");
            req.extend_from_slice(&443u16.to_be_bytes());
            s.write_all(&req).await.unwrap();
        });

        let (mut server_sock, _) = listener.accept().await.unwrap();
        let (host, port) = accept_socks5_dynamic_connect(&mut server_sock)
            .await
            .unwrap();
        assert_eq!(host, "example.com");
        assert_eq!(port, 443);
        client.await.unwrap();
    }
}
