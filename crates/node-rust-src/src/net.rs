use serde_json::Value;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthInfo {
    pub ok: bool,
    pub pid: Option<u32>,
    pub version: String,
}

fn resolve_addrs(host: &str, port: u16) -> Vec<SocketAddr> {
    let connect_host = if host == "0.0.0.0" {
        "127.0.0.1"
    } else {
        host
    };
    (connect_host, port)
        .to_socket_addrs()
        .map(|it| it.collect())
        .unwrap_or_default()
}

fn connect_timeout_any(host: &str, port: u16, timeout: Duration) -> Option<TcpStream> {
    if port == 0 {
        return None;
    }
    for addr in resolve_addrs(host, port) {
        if let Ok(stream) = TcpStream::connect_timeout(&addr, timeout) {
            let _ = stream.set_read_timeout(Some(timeout));
            let _ = stream.set_write_timeout(Some(timeout));
            return Some(stream);
        }
    }
    None
}

pub fn probe_tcp_port(host: &str, port: u16, timeout: Duration) -> bool {
    connect_timeout_any(host, port, timeout).is_some()
}

fn http_request(
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    body: Option<&str>,
    timeout: Duration,
) -> Option<(u16, String)> {
    let mut stream = connect_timeout_any(host, port, timeout)?;
    let req = if let Some(b) = body {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}",
            b.len()
        )
    } else {
        format!("{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n")
    };
    stream.write_all(req.as_bytes()).ok()?;
    let _ = stream.flush();

    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp);
    if resp.is_empty() {
        return None;
    }
    let text = String::from_utf8_lossy(&resp).to_string();
    let (head, body_part) = text
        .split_once("\r\n\r\n")
        .or_else(|| text.split_once("\n\n"))?;
    let status_line = head.lines().next()?;
    let code: u16 = status_line.split_whitespace().nth(1)?.parse().ok()?;
    Some((code, body_part.to_string()))
}

pub fn probe_health(host: &str, port: u16, timeout: Duration) -> Option<HealthInfo> {
    let (code, body) = http_request(host, port, "GET", "/api/health", None, timeout)?;
    if code != 200 {
        return None;
    }
    let parsed: Value = serde_json::from_str(body.trim()).ok()?;
    let obj = parsed.as_object()?;
    let ok = obj.get("ok").and_then(Value::as_bool).unwrap_or(false);
    if !ok {
        return None;
    }
    let pid = obj
        .get("pid")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let version = obj
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some(HealthInfo { ok, pid, version })
}

pub fn post_shutdown(host: &str, port: u16, timeout: Duration) -> bool {
    http_request(host, port, "POST", "/api/shutdown", Some("{}"), timeout)
        .map(|(code, _)| (200..300).contains(&code))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn tcp_port_probe_detects_listener_and_closed() {
        let _lock = crate::TEST_PORT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
        let port = listener.local_addr().unwrap().port();
        assert!(probe_tcp_port("127.0.0.1", port, Duration::from_millis(300)));
        drop(listener);
        let mut closed = false;
        for _ in 0..20 {
            if !probe_tcp_port("127.0.0.1", port, Duration::from_millis(200)) {
                closed = true;
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        assert!(closed, "port should close after listener drop");
        assert!(!probe_tcp_port("127.0.0.1", 0, Duration::from_millis(100)));
    }

    #[test]
    fn mock_health_and_shutdown_endpoints() {
        let _lock = crate::TEST_PORT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock http");
        let port = listener.local_addr().unwrap().port();

        let handle = thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut buf = [0u8; 1024];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if req.starts_with("GET /api/health") {
                        let body = r#"{"ok":true,"pid":7070,"version":"0.1.0"}"#;
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                    } else if req.starts_with("POST /api/shutdown") {
                        let body = r#"{"ok":true}"#;
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                    }
                }
            }
        });

        let health = probe_health("127.0.0.1", port, Duration::from_millis(500)).expect("health ok");
        assert!(health.ok);
        assert_eq!(health.pid, Some(7070));
        assert!(post_shutdown("127.0.0.1", port, Duration::from_millis(500)));
        let _ = handle.join();
    }
}
