use crate::{
    catalog,
    models::{DownloadTask, VersionInfo},
};
use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

pub struct DownloadManager {
    tasks: Mutex<HashMap<String, DownloadTask>>,
    cancellations: Mutex<HashMap<String, CancellationToken>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            tasks: Mutex::new(HashMap::new()),
            cancellations: Mutex::new(HashMap::new()),
        }
    }
    pub fn list(&self) -> Vec<DownloadTask> {
        let mut tasks: Vec<_> = self.tasks.lock().values().cloned().collect();
        tasks.sort_by(|a, b| b.id.cmp(&a.id));
        tasks
    }
    pub fn cancel(&self, id: &str) {
        self.update(id, |task| {
            task.status = "cancelled".into();
            task.speed = 0;
        });
        if let Some(token) = self.cancellations.lock().get(id) {
            token.cancel();
        }
    }
    pub fn pause(&self, id: &str) {
        self.update(id, |task| {
            if task.status == "downloading" || task.status == "queued" {
                task.status = "paused".into();
                task.speed = 0;
                task.error = None;
            }
        });
        if let Some(token) = self.cancellations.lock().get(id) {
            token.cancel();
        }
    }
    fn update(&self, id: &str, update: impl FnOnce(&mut DownloadTask)) {
        if let Some(task) = self.tasks.lock().get_mut(id) {
            update(task);
        }
    }

    pub fn begin_external(self: &Arc<Self>, version: VersionInfo) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        self.tasks.lock().insert(
            id.clone(),
            DownloadTask {
                id: id.clone(),
                version_id: version.id.clone(),
                name: format!("{} {}", version.kind.folder(), version.version),
                status: "downloading".into(),
                downloaded: 0,
                total: 0,
                speed: 0,
                source: "WSL2 / Ubuntu 官方仓库".into(),
                error: None,
            },
        );
        id
    }
    pub fn finish_external(&self, id: &str, error: Option<String>) {
        self.update(id, |task| {
            task.status = if error.is_some() {
                "failed"
            } else {
                "completed"
            }
            .into();
            task.error = error;
            task.speed = 0;
        });
    }

    pub async fn install_with_id(
        self: Arc<Self>,
        app: AppHandle,
        root: PathBuf,
        version: VersionInfo,
        id: String,
    ) -> Result<String> {
        if version.sha256.is_empty() || version.sha256.starts_with("PENDING_") {
            bail!("该版本缺少已核验的 SHA-256，已阻止安装");
        }
        {
            let cancellations = self.cancellations.lock();
            if cancellations.contains_key(&id) {
                bail!("该下载任务正在运行，请勿重复操作");
            }
            if self.tasks.lock().values().any(|task| {
                task.version_id == version.id
                    && matches!(task.status.as_str(), "queued" | "downloading" | "verifying")
            }) {
                bail!("该数据库版本已有下载或安装任务正在运行");
            }
        }
        let name = format!("{} {}", version.kind.folder(), version.version);
        self.tasks.lock().insert(
            id.clone(),
            DownloadTask {
                id: id.clone(),
                version_id: version.id.clone(),
                name,
                status: "queued".into(),
                downloaded: 0,
                total: version.size,
                speed: 0,
                source: version.url.clone(),
                error: None,
            },
        );
        let token = CancellationToken::new();
        self.cancellations.lock().insert(id.clone(), token.clone());
        app.emit("dashboard-changed", ())?;
        let result = self.run(&app, &root, &version, &id, token).await;
        match &result {
            Ok(_) => self.update(&id, |task| {
                task.status = "completed".into();
                task.downloaded = task.total;
                task.speed = 0;
            }),
            Err(error) => self.update(&id, |task| {
                task.status = if task.status == "cancelled" || task.status == "paused" {
                    task.status.clone()
                } else {
                    "failed".into()
                };
                task.error = Some(error.to_string());
                task.speed = 0;
            }),
        }
        self.cancellations.lock().remove(&id);
        app.emit("dashboard-changed", ())?;
        result.map(|_| id)
    }

    async fn run(
        &self,
        app: &AppHandle,
        root: &Path,
        version: &VersionInfo,
        id: &str,
        token: CancellationToken,
    ) -> Result<()> {
        let final_path = catalog::runtime_path(root, &version.id);
        if final_path.join(".ready").is_file() {
            return Ok(());
        }
        let downloads = root.join("downloads");
        std::fs::create_dir_all(&downloads)?;
        let filename = version
            .url
            .rsplit('/')
            .next()
            .context("下载地址缺少文件名")?;
        let archive = downloads.join(filename);
        let part = downloads.join(format!("{filename}.part"));
        let expected_size = if archive.exists() && sha256_file(&archive)? != version.sha256 {
            isolate_invalid_archive(&archive)?;
            self.download(app, &version.url, &part, id, token).await?
        } else if !archive.exists() {
            self.download(app, &version.url, &part, id, token).await?
        } else {
            if part.exists() {
                std::fs::remove_file(&part)?;
            }
            archive.metadata()?.len()
        };
        if part.exists() {
            if archive.exists() {
                isolate_invalid_archive(&archive)?;
            }
            std::fs::rename(&part, &archive)?;
        }
        self.update(id, |task| {
            task.status = "verifying".into();
            task.total = expected_size;
            task.downloaded = expected_size;
        });
        app.emit("dashboard-changed", ())?;
        let hash = sha256_file(&archive)?;
        if hash != version.sha256 {
            isolate_invalid_archive(&archive)?;
            bail!("SHA-256 校验失败，文件已隔离");
        }
        let staging = root
            .join("runtimes")
            .join(format!(".installing-{}", uuid::Uuid::new_v4()));
        let unpacked = staging.join("unpacked");
        std::fs::create_dir_all(&unpacked)?;
        let archive_clone = archive.clone();
        let unpacked_clone = unpacked.clone();
        tokio::task::spawn_blocking(move || extract_zip(&archive_clone, &unpacked_clone)).await??;
        if final_path.exists() {
            std::fs::remove_dir_all(&staging)?;
            bail!("运行时目录已存在但未标记完成，请检查后再安装");
        }
        let mut entries: Vec<_> =
            std::fs::read_dir(&unpacked)?.collect::<std::io::Result<Vec<_>>>()?;
        let source = if entries.len() == 1 && entries[0].file_type()?.is_dir() {
            entries.pop().unwrap().path()
        } else {
            unpacked
        };
        if let Some(parent) = final_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(source, &final_path)?;
        std::fs::write(final_path.join(".ready"), format!("sha256={hash}\n"))?;
        std::fs::remove_dir_all(staging)?;
        Ok(())
    }

    async fn download(
        &self,
        app: &AppHandle,
        url: &str,
        part: &Path,
        id: &str,
        token: CancellationToken,
    ) -> Result<u64> {
        if !url.starts_with("https://") {
            bail!("仅允许 HTTPS 下载");
        }
        let offset = part.metadata().map(|meta| meta.len()).unwrap_or(0);
        let client = reqwest::Client::builder()
            .user_agent("ObsidianDB/0.1")
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(60 * 30))
            .https_only(true)
            .build()?;
        let mut request = client.get(url);
        if offset > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let response = request.send().await?.error_for_status()?;
        if offset > 0 && response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            std::fs::remove_file(part)?;
            bail!("服务器不支持断点续传，请取消后重新下载");
        }
        let total = response.content_length().unwrap_or(0) + offset;
        self.update(id, |task| {
            task.status = "downloading".into();
            task.downloaded = offset;
            task.total = total;
        });
        app.emit("dashboard-changed", ())?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(offset > 0)
            .write(true)
            .truncate(offset == 0)
            .open(part)?;
        let mut stream = response.bytes_stream();
        let mut downloaded = offset;
        let mut last_tick = Instant::now();
        let mut last_bytes = downloaded;
        while let Some(chunk) = stream.next().await {
            if token.is_cancelled() {
                self.update(id, |task| {
                    if task.status != "paused" {
                        task.status = "cancelled".into();
                    }
                });
                bail!("下载已停止，可从已下载位置继续");
            }
            let chunk = chunk?;
            file.write_all(&chunk)?;
            downloaded += chunk.len() as u64;
            if last_tick.elapsed() >= Duration::from_millis(400) {
                let speed =
                    ((downloaded - last_bytes) as f64 / last_tick.elapsed().as_secs_f64()) as u64;
                self.update(id, |task| {
                    task.downloaded = downloaded;
                    task.speed = speed;
                });
                app.emit("dashboard-changed", ())?;
                last_tick = Instant::now();
                last_bytes = downloaded;
            }
        }
        file.flush()?;
        Ok(downloaded)
    }
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn isolate_invalid_archive(archive: &Path) -> Result<PathBuf> {
    let quarantine = archive.with_extension(format!("invalid-{}", uuid::Uuid::new_v4()));
    std::fs::rename(archive, &quarantine)
        .with_context(|| format!("无法隔离损坏的安装包：{}", archive.display()))?;
    Ok(quarantine)
}

fn extract_zip(archive: &Path, destination: &Path) -> Result<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let relative = entry
            .enclosed_name()
            .context("压缩包包含不安全路径")?
            .to_path_buf();
        if relative.components().any(|part| {
            matches!(
                part,
                std::path::Component::ParentDir | std::path::Component::Prefix(_)
            )
        }) {
            bail!("压缩包包含路径穿越");
        }
        if entry
            .unix_mode()
            .map(|mode| mode & 0o170000 == 0o120000)
            .unwrap_or(false)
        {
            bail!("不允许压缩包中的符号链接");
        }
        let target = destination.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut output = std::fs::File::create(&target)?;
            std::io::copy(&mut entry, &mut output)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hashes_known_bytes() {
        let path = std::env::temp_dir().join(format!("obsidian-{}.txt", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_file(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_zip_path_traversal() {
        let root = std::env::temp_dir().join(format!("obsidian-zip-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let archive = root.join("unsafe.zip");
        let file = std::fs::File::create(&archive).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file("../escaped.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"blocked").unwrap();
        writer.finish().unwrap();
        let error = extract_zip(&archive, &root.join("out")).unwrap_err();
        assert!(error.to_string().contains("不安全路径"));
        assert!(!root.parent().unwrap().join("escaped.txt").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn isolates_invalid_archive_without_overwrite() {
        let root = std::env::temp_dir().join(format!("obsidian-invalid-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let archive = root.join("runtime.zip");
        std::fs::write(&archive, b"damaged").unwrap();
        let quarantine = isolate_invalid_archive(&archive).unwrap();
        assert!(!archive.exists());
        assert_eq!(std::fs::read(quarantine).unwrap(), b"damaged");
        std::fs::remove_dir_all(root).unwrap();
    }
}
