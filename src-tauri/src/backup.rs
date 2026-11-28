use crate::models::{DatabaseKind, DbInstance};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
use zip::{write::FileOptions, CompressionMethod, ZipArchive, ZipWriter};

const FORMAT_VERSION: u32 = 1;
const MANIFEST: &str = "manifest.json";
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_FILES: usize = 200_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BackupManifest {
    format_version: u32,
    application: String,
    exported_at: String,
    name: String,
    kind: DatabaseKind,
    version: String,
    runtime_id: String,
    username: String,
    files: Vec<BackupFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BackupFile {
    path: String,
    size: u64,
    sha256: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub path: PathBuf,
    pub name: String,
    pub kind: DatabaseKind,
    pub version: String,
    pub runtime_id: String,
    pub username: String,
    pub exported_at: String,
    pub file_count: usize,
    pub total_bytes: u64,
}

fn collect_files(root: &Path, directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = std::fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            bail!("数据目录包含符号链接，已停止导出：{}", path.display());
        }
        if metadata.is_dir() {
            collect_files(root, &path, files)?;
        } else if metadata.is_file() {
            let relative = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            files.push(PathBuf::from(relative));
        } else {
            bail!("数据目录包含不支持的文件类型：{}", path.display());
        }
    }
    Ok(())
}

fn safe_archive_path(name: &str) -> Result<PathBuf> {
    if name.is_empty() || name.contains('\\') || name.contains("//") || !name.starts_with("data/") {
        bail!("备份包包含非法路径：{name}");
    }
    let path = Path::new(name);
    if path.components().any(|part| !matches!(part, Component::Normal(_))) {
        bail!("备份包包含非法路径：{name}");
    }
    Ok(path.to_path_buf())
}

fn read_manifest(archive: &mut ZipArchive<File>) -> Result<BackupManifest> {
    let file = archive.by_name(MANIFEST).context("备份包缺少 manifest.json")?;
    if file.size() > MAX_MANIFEST_BYTES { bail!("备份清单异常过大"); }
    let manifest: BackupManifest = serde_json::from_reader(file.take(MAX_MANIFEST_BYTES + 1))
        .context("备份清单格式无效")?;
    if manifest.format_version != FORMAT_VERSION || manifest.application != "obsidian-db" {
        bail!("不支持此备份格式或版本");
    }
    if manifest.name.trim().is_empty() || manifest.runtime_id.trim().is_empty() {
        bail!("备份清单缺少实例信息");
    }
    if manifest.files.len() > MAX_FILES { bail!("备份包文件数量超过安全限制"); }
    let mut paths = HashSet::new();
    for file in &manifest.files {
        safe_archive_path(&file.path)?;
        if file.sha256.len() != 64 || !file.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            bail!("备份清单包含无效的 SHA-256");
        }
        if !paths.insert(file.path.clone()) { bail!("备份清单包含重复路径"); }
    }
    Ok(manifest)
}

fn info(path: &Path, manifest: BackupManifest) -> Result<BackupInfo> {
    let total_bytes = manifest.files.iter().try_fold(0_u64, |sum, file| sum.checked_add(file.size))
        .context("备份文件过大")?;
    Ok(BackupInfo {
        path: path.to_path_buf(), name: manifest.name, kind: manifest.kind,
        version: manifest.version, runtime_id: manifest.runtime_id,
        username: manifest.username, exported_at: manifest.exported_at,
        file_count: manifest.files.len(), total_bytes,
    })
}

pub fn inspect(path: &Path) -> Result<BackupInfo> {
    let file = File::open(path).with_context(|| format!("无法打开备份包：{}", path.display()))?;
    let mut archive = ZipArchive::new(file).context("不是有效的 Obsidian DB 备份包")?;
    let manifest = read_manifest(&mut archive)?;
    info(path, manifest)
}

pub fn export(instance: &DbInstance, destination: &Path) -> Result<BackupInfo> {
    if destination.starts_with(&instance.root) { bail!("备份包不能保存在实例目录内部"); }
    let parent = destination.parent().context("请选择有效的备份保存位置")?;
    std::fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".obsidian-export-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<BackupInfo> {
        let file = File::create(&temporary)?;
        let mut zip = ZipWriter::new(file);
        let options = FileOptions::<()>::default().compression_method(CompressionMethod::Deflated);
        let data = instance.root.join("data");
        std::fs::create_dir_all(&data)?;
        let mut relative_files = Vec::new();
        collect_files(&instance.root, &data, &mut relative_files)?;
        relative_files.sort();
        if relative_files.len() > MAX_FILES { bail!("实例文件数量超过导出限制"); }
        let mut files = Vec::new();
        for relative in relative_files {
            let name = relative.to_string_lossy().replace('\\', "/");
            safe_archive_path(&name)?;
            zip.start_file(&name, options)?;
            let mut source = File::open(instance.root.join(&relative))?;
            let mut buffer = [0_u8; 1024 * 1024];
            let mut hasher = Sha256::new();
            let mut size = 0_u64;
            loop {
                let count = source.read(&mut buffer)?;
                if count == 0 { break; }
                zip.write_all(&buffer[..count])?;
                hasher.update(&buffer[..count]);
                size = size.checked_add(count as u64).context("备份文件过大")?;
            }
            files.push(BackupFile { path: name, size, sha256: hex::encode(hasher.finalize()) });
        }
        let manifest = BackupManifest {
            format_version: FORMAT_VERSION, application: "obsidian-db".into(),
            exported_at: chrono::Utc::now().to_rfc3339(), name: instance.name.clone(),
            kind: instance.kind, version: instance.version.clone(), runtime_id: instance.runtime_id.clone(),
            username: instance.username.clone(), files,
        };
        zip.start_file(MANIFEST, options)?;
        serde_json::to_writer_pretty(&mut zip, &manifest)?;
        let output = zip.finish()?;
        output.sync_all()?;
        drop(output);
        if destination.exists() { std::fs::remove_file(destination).context("无法替换已有备份文件")?; }
        std::fs::rename(&temporary, destination)?;
        info(destination, manifest)
    })();
    if result.is_err() { let _ = std::fs::remove_file(&temporary); }
    result
}

pub fn restore(path: &Path, staging: &Path) -> Result<BackupInfo> {
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file).context("不是有效的 Obsidian DB 备份包")?;
    let manifest = read_manifest(&mut archive)?;
    let expected: HashMap<String, BackupFile> = manifest.files.iter()
        .map(|file| (file.path.clone(), file.clone())).collect();
    let mut restored = HashSet::new();
    std::fs::create_dir_all(staging.join("data"))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        if name == MANIFEST || entry.is_dir() { continue; }
        if entry.unix_mode().map(|mode| mode & 0o170000 == 0o120000).unwrap_or(false) {
            bail!("备份包不能包含符号链接");
        }
        let relative = safe_archive_path(&name)?;
        let expected_file = expected.get(&name).context("备份包包含清单之外的文件")?;
        if entry.size() != expected_file.size { bail!("文件大小与备份清单不符：{name}"); }
        let target = staging.join(relative);
        if let Some(parent) = target.parent() { std::fs::create_dir_all(parent)?; }
        let mut output = File::create(&target)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 1024 * 1024];
        let mut size = 0_u64;
        loop {
            let count = entry.read(&mut buffer)?;
            if count == 0 { break; }
            output.write_all(&buffer[..count])?;
            hasher.update(&buffer[..count]);
            size = size.checked_add(count as u64).context("恢复文件过大")?;
        }
        output.sync_all()?;
        if size != expected_file.size || hex::encode(hasher.finalize()) != expected_file.sha256 {
            bail!("SHA-256 校验失败：{name}");
        }
        restored.insert(name);
    }
    if restored.len() != expected.len() { bail!("备份包缺少清单中的数据文件"); }
    info(path, manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::InstanceStatus;

    fn instance(root: PathBuf) -> DbInstance {
        DbInstance { id: "source".into(), name: "迁移测试".into(), kind: DatabaseKind::Postgres,
            version: "17.2".into(), runtime_id: "postgres-17.2".into(), port: 5432,
            username: "postgres".into(), status: InstanceStatus::Stopped, root, pid: None,
            created_at: chrono::Utc::now().to_rfc3339(), last_error: None,
            uptime_seconds: 0, memory_bytes: 0, started_at: None }
    }
    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("obsidian-backup-{name}-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn backup_round_trip_verifies_every_file() {
        let root = temp("roundtrip");
        let source = root.join("source");
        std::fs::create_dir_all(source.join("data/base/1")).unwrap();
        std::fs::write(source.join("data/base/1/1234"), b"database pages-012").unwrap();
        std::fs::write(source.join("data/PG_VERSION"), b"17\n").unwrap();
        let archive = root.join("backup.zip");
        let exported = export(&instance(source), &archive).unwrap();
        assert_eq!(exported.file_count, 2);
        let restored = root.join("restored");
        restore(&archive, &restored).unwrap();
        assert_eq!(std::fs::read(restored.join("data/base/1/1234")).unwrap(), b"database pages-012");
        assert_eq!(std::fs::read_to_string(restored.join("data/PG_VERSION")).unwrap(), "17\n");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_checksum_mismatch() {
        let root = temp("tampered");
        let source = root.join("source");
        std::fs::create_dir_all(source.join("data")).unwrap();
        std::fs::write(source.join("data/value"), b"original").unwrap();
        let archive = root.join("backup.zip");
        export(&instance(source), &archive).unwrap();
        let file = File::open(&archive).unwrap();
        let mut input = ZipArchive::new(file).unwrap();
        let output = File::create(root.join("tampered.zip")).unwrap();
        let mut output = ZipWriter::new(output);
        let options = FileOptions::<()>::default();
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            let name = entry.name().to_string();
            output.start_file(name, options).unwrap();
            if entry.name() == "data/value" { output.write_all(b"modified").unwrap(); }
            else { std::io::copy(&mut entry, &mut output).unwrap(); }
        }
        output.finish().unwrap();
        let error = restore(&root.join("tampered.zip"), &root.join("restored")).unwrap_err();
        assert!(error.to_string().contains("文件大小") || error.to_string().contains("SHA-256"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_unsafe_paths() {
        let error = safe_archive_path("data/../outside").unwrap_err();
        assert!(error.to_string().contains("非法路径"));
        assert!(safe_archive_path("../outside").is_err());
        assert!(safe_archive_path("data\\outside").is_err());
    }
}
