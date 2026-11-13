//! Local named-pipe/Unix-domain transport. No TCP listener or model SDK.
use crate::{Event, Options, protocol};
use anyhow::{Context, Result, ensure};
use interprocess::local_socket::{
    GenericNamespaced, Listener, ListenerOptions, Stream, prelude::*,
};
use sha2::{Digest, Sha256};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use winit::event_loop::EventLoopProxy;

pub fn endpoint_for(path: &Path) -> Result<String> {
    let path = std::path::absolute(path)?;
    let normalized = path.to_string_lossy().replace('\\', "/").to_lowercase();
    Ok(format!("torutgen-{:x}", Sha256::digest(normalized.as_bytes()))[..33].to_owned())
}
fn valid_endpoint(endpoint: &str) -> Result<()> {
    ensure!(
        !endpoint.is_empty()
            && endpoint.len() <= 80
            && endpoint
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
        "Invalid local endpoint name"
    );
    Ok(())
}
pub fn listener(endpoint: &str) -> Result<Listener> {
    valid_endpoint(endpoint)?;
    Ok(ListenerOptions::new()
        .name(endpoint.to_ns_name::<GenericNamespaced>()?)
        .create_sync()?)
}
fn connect(endpoint: &str) -> Result<Stream> {
    valid_endpoint(endpoint)?;
    Ok(Stream::connect(
        endpoint.to_ns_name::<GenericNamespaced>()?,
    )?)
}
pub fn serve(listener: Listener, proxy: EventLoopProxy<Event>) {
    std::thread::spawn(move || {
        static NEXT_CLIENT: AtomicU64 = AtomicU64::new(1);
        for connection in listener.incoming() {
            let Ok(connection) = connection else { continue };
            let proxy = proxy.clone();
            let client_id = NEXT_CLIENT.fetch_add(1, Ordering::Relaxed);
            std::thread::spawn(move || {
                let _ = proxy.send_event(Event::ClientConnected(client_id));
                let mut reader = BufReader::new(connection);
                loop {
                    let mut line = String::new();
                    let read = (&mut reader).take(1_048_577).read_line(&mut line);
                    if !matches!(read,Ok(n) if n>0) {
                        break;
                    }
                    if line.len() > 1_048_576 {
                        let _ = writeln!(
                            reader.get_mut(),
                            "{}",
                            protocol::error(
                                serde_json::Value::Null,
                                -32700,
                                "Request exceeds 1 MiB"
                            )
                        );
                        break;
                    }
                    if line.trim().is_empty() {
                        continue;
                    }
                    let response = match serde_json::from_str(&line) {
                        Ok(request) => {
                            let (sender, receiver) = mpsc::sync_channel(1);
                            if proxy
                                .send_event(Event::Rpc {
                                    request,
                                    reply: Some(sender),
                                    client_id,
                                })
                                .is_err()
                            {
                                break;
                            }
                            match receiver.recv_timeout(Duration::from_secs(30)) {
                                Ok(value) => value,
                                Err(_) => break,
                            }
                        }
                        Err(error) => Some(protocol::error(
                            serde_json::Value::Null,
                            -32700,
                            &error.to_string(),
                        )),
                    };
                    if let Some(response) = response
                        && writeln!(reader.get_mut(), "{response}")
                            .and_then(|_| reader.get_mut().flush())
                            .is_err()
                    {
                        break;
                    }
                }
                let _ = proxy.send_event(Event::ClientDisconnected(client_id));
            });
        }
    });
}

/// MCP clients own only this bridge. Closing stdin never owns/closes Studio.
pub fn bridge(options: &Options) -> Result<()> {
    let endpoint = options
        .connect
        .clone()
        .or_else(|| options.endpoint.clone())
        .unwrap_or(endpoint_for(&options.project)?);
    let stream = match connect(&endpoint) {
        Ok(stream) => stream,
        Err(error) => {
            if options.connect.is_some() {
                return Err(error.context("Studio is not running at the requested endpoint"));
            }
            let mut child = Command::new(std::env::current_exe()?);
            child
                .arg("--project")
                .arg(&options.project)
                .arg("--output-dir")
                .arg(&options.output)
                .arg("--backend")
                .arg(&options.backend)
                .arg("--endpoint")
                .arg(&endpoint)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if options.software {
                child.arg("--software");
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                child.creation_flags(0x08000000);
            }
            let mut process = child.spawn().context("Could not start Studio")?;
            let deadline = Instant::now() + Duration::from_secs(25);
            loop {
                if let Ok(stream) = connect(&endpoint) {
                    break stream;
                }
                if let Some(status) = process.try_wait()? {
                    anyhow::bail!("Studio exited during startup: {status}");
                }
                ensure!(
                    Instant::now() < deadline,
                    "Timed out waiting for Studio endpoint {endpoint}"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    };
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut output = io::stdout().lock();
    let mut stream = BufReader::new(stream);
    loop {
        let mut line = String::new();
        let size = (&mut input).take(1_048_577).read_line(&mut line)?;
        if size == 0 {
            break;
        }
        ensure!(line.len() <= 1_048_576, "Request exceeds 1 MiB");
        if line.trim().is_empty() {
            continue;
        }
        let expects_response = serde_json::from_str::<serde_json::Value>(&line)
            .map(|v| {
                v.get("id").is_some()
                    || !v.is_object()
                    || v["jsonrpc"] != "2.0"
                    || !v["method"].is_string()
            })
            .unwrap_or(true);
        stream.get_mut().write_all(line.as_bytes())?;
        stream.get_mut().flush()?;
        if expects_response {
            let mut reply = String::new();
            let size = (&mut stream)
                .take(128 * 1024 * 1024 + 1)
                .read_line(&mut reply)?;
            ensure!(
                size > 0 && reply.len() <= 128 * 1024 * 1024,
                "Studio connection closed or response too large"
            );
            output.write_all(reply.as_bytes())?;
            output.flush()?;
        }
    }
    Ok(())
}
