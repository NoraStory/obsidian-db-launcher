use crate::models::DbInstance;
use anyhow::{bail, Context, Result};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const DISTRO: &str = "ObsidianRedis";

fn quote_redis(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn command(args: &[String]) -> Command {
    let mut command = Command::new("wsl.exe");
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    command
}

async fn run(args: Vec<String>, input: Option<&str>, timeout: u64) -> Result<String> {
    let mut command = command(&args);
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command
        .spawn()
        .context("无法调用 WSL2，请确认已安装适用于 Linux 的 Windows 子系统")?;
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .await?;
    }
    let output = tokio::time::timeout(Duration::from_secs(timeout), child.wait_with_output())
        .await
        .context("WSL 操作超时")??;
    let looks_utf16 = output.stdout.len() > 2
        && output
            .stdout
            .iter()
            .skip(1)
            .step_by(2)
            .filter(|byte| **byte == 0)
            .count()
            > output.stdout.len() / 4;
    let text = if looks_utf16 {
        String::from_utf16_lossy(
            &output
                .stdout
                .chunks(2)
                .map(|chunk| u16::from_le_bytes([chunk[0], chunk.get(1).copied().unwrap_or(0)]))
                .collect::<Vec<_>>(),
        )
    } else {
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        bail!("WSL 操作失败：{}{}", text, stderr);
    }
    Ok(text)
}

pub async fn ensure_available() -> Result<()> {
    run(vec!["--status".into()], None, 15).await.context(
        "WSL2 尚不可用。请先在 Windows 功能中启用 WSL2 并完成重启；启动器不会自动修改系统功能",
    )?;
    Ok(())
}

pub async fn install(root: &Path, mirror: &str) -> Result<()> {
    ensure_available().await?;
    let disk = root.join("redis-wsl");
    std::fs::create_dir_all(&disk)?;
    let list = run(vec!["--list".into(), "--quiet".into()], None, 20).await?;
    if !list
        .lines()
        .any(|line| line.trim_matches(char::from(0)).trim() == DISTRO)
    {
        run(
            vec![
                "--install".into(),
                "--distribution".into(),
                "Ubuntu-24.04".into(),
                "--name".into(),
                DISTRO.into(),
                "--location".into(),
                disk.display().to_string(),
                "--no-launch".into(),
            ],
            None,
            1200,
        )
        .await
        .context("无法导入应用专属 Ubuntu。请确认当前 WSL 支持 --name 与 --location")?;
    }
    let apt = match mirror { "mirror" => "sed -i 's|http://archive.ubuntu.com/ubuntu|https://mirrors.tuna.tsinghua.edu.cn/ubuntu|g; s|http://security.ubuntu.com/ubuntu|https://mirrors.tuna.tsinghua.edu.cn/ubuntu|g' /etc/apt/sources.list /etc/apt/sources.list.d/ubuntu.sources 2>/dev/null || true; ", _ => "" };
    let script = format!("export DEBIAN_FRONTEND=noninteractive; {apt} apt-get update && apt-get install -y redis-server && touch /etc/obsidian-redis-ready");
    run(
        vec![
            "--distribution".into(),
            DISTRO.into(),
            "--user".into(),
            "root".into(),
            "--".into(),
            "bash".into(),
            "-lc".into(),
            script,
        ],
        None,
        1200,
    )
    .await?;
    std::fs::write(
        disk.join(".ready"),
        "Ubuntu 24.04 / Redis official repository\n",
    )?;
    Ok(())
}

fn redis_args(instance: &DbInstance, program: &str) -> Vec<String> {
    vec![
        "--distribution".into(),
        DISTRO.into(),
        "--user".into(),
        "root".into(),
        "--".into(),
        program.into(),
        "-p".into(),
        instance.port.to_string(),
    ]
}

pub async fn start(instance: &DbInstance, password: &str) -> Result<()> {
    let config = format!("bind 127.0.0.1\nprotected-mode yes\nport {}\ndaemonize yes\npidfile /var/run/redis/obsidian-{}.pid\ndir /var/lib/redis\nlogfile /var/log/redis/obsidian-{}.log\nrequirepass {}\n", instance.port, instance.id, instance.id, quote_redis(password));
    run(
        vec![
            "--distribution".into(),
            DISTRO.into(),
            "--user".into(),
            "root".into(),
            "--".into(),
            "tee".into(),
            format!("/etc/redis/obsidian-{}.conf", instance.id),
        ],
        Some(&config),
        20,
    )
    .await?;
    let config_path = format!("/etc/redis/obsidian-{}.conf", instance.id);
    run(
        vec![
            "--distribution".into(),
            DISTRO.into(),
            "--user".into(),
            "root".into(),
            "--".into(),
            "redis-server".into(),
            config_path,
        ],
        None,
        20,
    )
    .await?;
    wait_ready(instance, password).await
}

async fn ping(instance: &DbInstance, password: &str) -> Result<()> {
    let input = format!("AUTH default {}\nPING\n", quote_redis(password));
    let output = run(redis_args(instance, "redis-cli"), Some(&input), 10).await?;
    if !output.contains("PONG") {
        bail!("Redis 未通过 PING 健康检查");
    }
    Ok(())
}

pub async fn wait_ready(instance: &DbInstance, password: &str) -> Result<()> {
    let mut error = None;
    for _ in 0..40 {
        match ping(instance, password).await {
            Ok(()) => return Ok(()),
            Err(e) => error = Some(e),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err(error.unwrap_or_else(|| anyhow::anyhow!("Redis 健康检查超时")))
}

pub async fn stop(instance: &DbInstance, password: &str) -> Result<()> {
    let input = format!("AUTH default {}\nSHUTDOWN NOSAVE\n", quote_redis(password));
    let _ = run(redis_args(instance, "redis-cli"), Some(&input), 15).await;
    Ok(())
}

pub async fn change_password(instance: &DbInstance, old: &str, new: &str) -> Result<()> {
    let input = format!(
        "AUTH default {}\nCONFIG SET requirepass {}\n",
        quote_redis(old),
        quote_redis(new)
    );
    run(redis_args(instance, "redis-cli"), Some(&input), 15).await?;
    Ok(())
}

pub async fn remove(instance: &DbInstance, password: &str) -> Result<()> {
    stop(instance, password).await?;
    let _ = run(
        vec![
            "--distribution".into(),
            DISTRO.into(),
            "--user".into(),
            "root".into(),
            "--".into(),
            "rm".into(),
            "-f".into(),
            format!("/etc/redis/obsidian-{}.conf", instance.id),
        ],
        None,
        20,
    )
    .await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::quote_redis;

    #[test]
    fn quotes_redis_passwords_without_shell_interpolation() {
        assert_eq!(quote_redis("a b\"c\\d"), "\"a b\\\"c\\\\d\"");
    }
}
