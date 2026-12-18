//! `durero serve` — vista previa HTTP limitada a loopback con recompilación.
//!
//! El servidor nunca escucha en interfaces de red: fija `127.0.0.1`, acepta
//! únicamente rutas conocidas y no sirve archivos del directorio de trabajo.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MAX_REQUEST_BYTES: usize = 8192;

struct Preview {
    html: Vec<u8>,
    ok: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Fingerprint {
    modified: Option<SystemTime>,
    len: u64,
    hash: u64,
}

fn fingerprint(path: &Path) -> std::io::Result<Fingerprint> {
    use std::hash::{Hash, Hasher};
    let metadata = std::fs::metadata(path)?;
    let contents = std::fs::read(path)?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    contents.hash(&mut hasher);
    Ok(Fingerprint {
        modified: metadata.modified().ok(),
        len: metadata.len(),
        hash: hasher.finish(),
    })
}

/// Arranca el preview local. `compile` ejecuta el pipeline Durero y devuelve 0
/// si produjo el HTML, o un código no cero si el documento no compila.
pub fn serve(
    source: &Path,
    out_dir: PathBuf,
    port: u16,
    interval_ms: u64,
    mut compile: impl FnMut() -> i32,
) -> Result<(), String> {
    if !source.is_file() {
        return Err(format!("no existe el documento {}", source.display()));
    }
    let source = source
        .canonicalize()
        .map_err(|e| format!("no se pudo resolver {}: {e}", source.display()))?;
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| format!("no se pudo crear {}: {e}", out_dir.display()))?;
    let html_path = out_dir.join(format!(
        "{}.html",
        source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("documento")
    ));

    let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port))
        .map_err(|e| format!("no se pudo escuchar en 127.0.0.1:{port}: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("no se pudo configurar el servidor HTTP: {e}"))?;
    let address = listener
        .local_addr()
        .map_err(|e| format!("no se pudo consultar el puerto local: {e}"))?;

    let mut revision = 0u64;
    let mut seen = fingerprint(&source).ok();
    let mut page = rebuild(&html_path, &source, &mut revision, &mut compile);
    println!(
        "[serve] vista previa en http://127.0.0.1:{}",
        address.port()
    );
    println!(
        "[serve] vigilando {} (cada {} ms; solo acceso local)",
        source.display(),
        interval_ms
    );

    loop {
        match listener.accept() {
            Ok((mut stream, peer)) => {
                if !peer.ip().is_loopback() {
                    let _ = respond(
                        &mut stream,
                        403,
                        "text/plain; charset=utf-8",
                        b"Forbidden\n",
                    );
                } else if let Some(request) = read_request(&mut stream) {
                    let (status, content_type, body) = match request {
                        Some((_method, host, _target)) if !local_host(&host) => {
                            (403, "text/plain; charset=utf-8", b"Forbidden\n".to_vec())
                        }
                        Some((method, _, target)) if method == "GET" && target == "/" => {
                            (200, "text/html; charset=utf-8", page.html.clone())
                        }
                        Some((method, _, target))
                            if method == "GET" && target == "/__durero/status" =>
                        {
                            let body = format!("{{\"revision\":{revision},\"ok\":{}}}", page.ok);
                            (200, "application/json; charset=utf-8", body.into_bytes())
                        }
                        Some((method, _, _)) if method != "GET" => (
                            405,
                            "text/plain; charset=utf-8",
                            b"Method Not Allowed\n".to_vec(),
                        ),
                        Some(_) => (404, "text/plain; charset=utf-8", b"Not Found\n".to_vec()),
                        None => (400, "text/plain; charset=utf-8", b"Bad Request\n".to_vec()),
                    };
                    let _ = respond(&mut stream, status, content_type, &body);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => eprintln!("[serve] error aceptando conexión: {e}"),
        }

        std::thread::sleep(Duration::from_millis(interval_ms));
        if let Ok(now) = fingerprint(&source) {
            if Some(now) != seen {
                seen = Some(now);
                println!(
                    "[serve] cambio detectado en {}; recompilando",
                    source.display()
                );
                page = rebuild(&html_path, &source, &mut revision, &mut compile);
            }
        }
    }
}

fn rebuild(
    html_path: &Path,
    source: &Path,
    revision: &mut u64,
    compile: &mut impl FnMut() -> i32,
) -> Preview {
    *revision = revision.saturating_add(1);
    if compile() == 0 {
        match std::fs::read(html_path) {
            Ok(html) => {
                println!("[serve] compilación {} correcta", *revision);
                return Preview {
                    html: with_reload_probe(&html, *revision),
                    ok: true,
                };
            }
            Err(e) => eprintln!(
                "[serve] compiló, pero no se pudo leer el HTML {}: {e}",
                html_path.display()
            ),
        }
    } else {
        eprintln!(
            "[serve] la compilación {} falló; se muestra el error en el preview",
            *revision
        );
    }
    Preview {
        html: error_page(source, *revision),
        ok: false,
    }
}

fn with_reload_probe(html: &[u8], revision: u64) -> Vec<u8> {
    let probe = format!(
        "<script>(()=>{{const r={revision};setInterval(async()=>{{try{{const s=await fetch('/__durero/status',{{cache:'no-store'}}).then(x=>x.json());if(s.revision!==r)location.reload()}}catch{{}}}},700)}})();</script>"
    );
    let mut result = html.to_vec();
    if let Some(index) = result.windows(7).rposition(|window| window == b"</body>") {
        result.splice(index..index, probe.bytes());
    } else {
        result.extend_from_slice(probe.as_bytes());
    }
    result
}

fn error_page(source: &Path, revision: u64) -> Vec<u8> {
    let path = escape_html(&source.display().to_string());
    format!(
        "<!doctype html><html lang=\"es\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Error de compilación · Durero</title><body style=\"font:16px system-ui,sans-serif;max-width:52rem;margin:4rem auto;padding:0 1rem;color:#24292f\"><h1 style=\"color:#b42318\">No se pudo compilar el documento</h1><p><code>{path}</code></p><p>Revisa el diagnóstico en la terminal. El preview se actualizará al corregir y guardar el archivo.</p><script>(()=>{{const r={revision};setInterval(async()=>{{try{{const s=await fetch('/__durero/status',{{cache:'no-store'}}).then(x=>x.json());if(s.revision!==r)location.reload()}}catch{{}}}},700)}})();</script></body></html>"
    )
    .into_bytes()
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn read_request(stream: &mut TcpStream) -> Option<Option<(String, String, String)>> {
    use std::io::ErrorKind;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let mut request = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                request.extend_from_slice(&chunk[..n]);
                if request.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
                if request.len() > MAX_REQUEST_BYTES {
                    return Some(None);
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut => break,
            Err(_) => return Some(None),
        }
    }
    let text = std::str::from_utf8(&request).ok()?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?.to_owned();
    let target = first.next()?.to_owned();
    if first.next()? != "HTTP/1.1" && !text.starts_with("HTTP/1.0") {
        return Some(None);
    }
    let host = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim().to_owned());
    Some(host.map(|host| (method, host, target)))
}

fn local_host(value: &str) -> bool {
    let authority = value.trim().to_ascii_lowercase();
    let host = if authority.starts_with('[') {
        authority.find(']').map_or("", |end| &authority[..=end])
    } else {
        authority
            .rsplit_once(':')
            .map_or(authority.as_str(), |(host, port)| {
                if port.bytes().all(|b| b.is_ascii_digit()) {
                    host
                } else {
                    authority.as_str()
                }
            })
    };
    host == "localhost" || host == "127.0.0.1" || host == "[::1]"
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    write!(stream, "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", body.len())?;
    stream.write_all(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_acepta_authorities_loopback() {
        for host in [
            "localhost",
            "localhost:3000",
            "127.0.0.1",
            "127.0.0.1:4173",
            "[::1]:8080",
        ] {
            assert!(local_host(host), "{host}");
        }
        for host in [
            "example.com",
            "192.168.1.2:3000",
            "localhost.evil",
            "127.0.0.2",
        ] {
            assert!(!local_host(host), "{host}");
        }
    }

    #[test]
    fn el_preview_error_escapa_la_ruta_y_declara_error() {
        let html = error_page(Path::new("<demo>.dur"), 2);
        let html = String::from_utf8(html).unwrap();
        assert!(html.contains("No se pudo compilar el documento"));
        assert!(html.contains("&lt;demo&gt;.dur"));
    }
}
