use crate::models::{DatabaseKind, DbInstance};
use anyhow::{bail, Result};
use std::net::TcpListener;

pub fn is_free(port: u16) -> bool {
    if port < 1024 || in_excluded_range(port) {
        return false;
    }
    if TcpListener::bind(("127.0.0.1", port)).is_err() {
        return false;
    }
    match TcpListener::bind(("::1", port)) {
        Ok(listener) => drop(listener),
        Err(error) if error.kind() == std::io::ErrorKind::AddrNotAvailable => {}
        Err(_) => return false,
    }
    true
}

pub fn validate(port: u16, instances: &[DbInstance], current_id: Option<&str>) -> Result<()> {
    if port < 1024 {
        bail!("为避免系统服务冲突，端口不能小于 1024");
    }
    if instances
        .iter()
        .any(|item| item.port == port && Some(item.id.as_str()) != current_id)
    {
        bail!("端口 {port} 已被其他实例预留");
    }
    if !is_free(port) {
        bail!("端口 {port} 已被占用或位于 Windows 排除范围");
    }
    Ok(())
}

pub fn next_available(kind: DatabaseKind, instances: &[DbInstance]) -> Result<u16> {
    let start = kind.default_port();
    for port in start..=start.saturating_add(2000) {
        if !instances.iter().any(|item| item.port == port) && is_free(port) {
            return Ok(port);
        }
    }
    bail!("未找到可用端口，请手动指定")
}

#[cfg(windows)]
fn in_excluded_range(port: u16) -> bool {
    use std::sync::OnceLock;
    static RANGES: OnceLock<Vec<(u16, u16)>> = OnceLock::new();
    let ranges = RANGES.get_or_init(|| {
        let output = std::process::Command::new("netsh")
            .args([
                "interface",
                "ipv4",
                "show",
                "excludedportrange",
                "protocol=tcp",
            ])
            .output();
        let mut ranges = Vec::new();
        if let Ok(output) = output {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                let numbers: Vec<u16> = line
                    .split_whitespace()
                    .filter_map(|part| part.parse().ok())
                    .collect();
                if numbers.len() == 2 {
                    ranges.push((numbers[0], numbers[1]));
                }
            }
        }
        ranges
    });
    ranges
        .iter()
        .any(|(start, end)| port >= *start && port <= *end)
}

#[cfg(not(windows))]
fn in_excluded_range(_port: u16) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_privileged_ports() {
        assert!(!is_free(80));
    }
    #[test]
    fn rejects_bound_port() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(!is_free(port));
    }
    #[test]
    fn finds_stable_candidate() {
        let port = next_available(DatabaseKind::Mysql, &[]).unwrap();
        assert!(port >= 3306);
    }
}
