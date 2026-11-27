use crate::{models::DbInstance, process, state::AppState};
use anyhow::{Context, Result};
use serde::Serialize;
use std::{io::Write, path::Path};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticManifest<'a> {
    application: &'static str,
    version: &'static str,
    generated_at: String,
    instance: &'a DbInstance,
    credential_included: bool,
}

/// 导出只含单个实例的脱敏诊断包，不复制数据库数据或凭据。
pub fn export_instance(state: &AppState, id: &str, destination: &Path) -> Result<()> {
    let instance = state.instance_for_export(id)?;
    let logs = state
        .logs(id)
        .unwrap_or_else(|error| format!("日志读取失败：{error}"));
    let file = std::fs::File::create(destination).context("无法创建诊断文件")?;
    let mut archive = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    archive.start_file("instance.json", options)?;
    archive.write_all(
        serde_json::to_string_pretty(&DiagnosticManifest {
            application: "Obsidian DB",
            version: env!("CARGO_PKG_VERSION"),
            generated_at: chrono::Utc::now().to_rfc3339(),
            instance: &instance,
            credential_included: false,
        })?
        .as_bytes(),
    )?;
    archive.start_file("logs-redacted.txt", options)?;
    archive.write_all(process::redact(&logs).as_bytes())?;
    archive.start_file("README.txt", options)?;
    archive.write_all(
        "此诊断包不包含数据库数据、Windows 凭据或明文连接密码。发送前仍建议检查日志内容。\r\n"
            .as_bytes(),
    )?;
    archive.finish()?;
    Ok(())
}
