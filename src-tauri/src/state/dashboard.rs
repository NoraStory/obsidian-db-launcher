use super::{directory_size, read_log_tail, AppState};
use crate::{
    catalog, credentials,
    models::{
        DashboardData, InstanceStatus, InstanceUsage, LogTail, QueryResult, StorageUsage,
    },
    process,
};
use anyhow::{bail, Context, Result};
use std::{
    collections::HashMap,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

impl AppState {
    pub fn dashboard(&self) -> Result<DashboardData> {
        let root = self.root();
        let store = self.store.lock();
        let mut instances = store.instances()?;
        let system = sysinfo::System::new_all();
        for instance in &mut instances {
            if instance.status == InstanceStatus::Running {
                if let Some(started) = instance.started_at {
                    instance.uptime_seconds =
                        (chrono::Utc::now() - started).num_seconds().max(0) as u64;
                }
                if let Some(pid) = instance.pid {
                    instance.memory_bytes = system
                        .process(sysinfo::Pid::from_u32(pid))
                        .map(|p| p.memory())
                        .unwrap_or(0);
                }
            }
        }
        Ok(DashboardData {
            instances,
            versions: catalog::all(&root),
            downloads: self.downloads.list(),
            settings: store.settings(&root)?,
            data_root_bytes: directory_size(&root),
        })
    }

    pub fn logs(&self, id: &str) -> Result<String> {
        let instance = self.instance(id)?;
        let path = instance.root.join("logs").join("server.log");
        let launcher = instance.root.join("logs").join("launcher.log");
        let mut text = read_log_tail(&path).unwrap_or_else(|_| "暂无数据库输出".into());
        if let Ok(extra) = read_log_tail(&launcher) {
            text.push_str("\n--- 启动器输出 ---\n");
            text.push_str(&extra);
        }
        Ok(process::redact(&tail_text(&text, 512 * 1024)))
    }

    /// 读取指定日志文件末尾 64KB，供前端轮询实现实时日志。
    pub fn log_tail(&self, id: &str, source: &str) -> Result<LogTail> {
        let instance = self.instance(id)?;
        let file = if source == "launcher" {
            "launcher.log"
        } else {
            "server.log"
        };
        let path = instance.root.join("logs").join(file);
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let content = read_log_tail(&path)
            .map(|text| process::redact(&tail_text(&text, 64 * 1024)))
            .unwrap_or_default();
        Ok(LogTail { content, size })
    }

    pub fn reveal_password(&self, id: &str) -> Result<String> {
        self.instance(id)?;
        credentials::load(id)
    }

    /// 统计数据根目录各分区占用；默认使用 30 秒缓存避免频繁扫盘。
    pub async fn storage_usage(self: Arc<Self>, force: bool) -> Result<StorageUsage> {
        if !force {
            if let Some((at, usage)) = self.storage_cache.lock().as_ref() {
                if at.elapsed() < Duration::from_secs(30) {
                    return Ok(usage.clone());
                }
            }
        }
        let root = self.root();
        let names: HashMap<String, String> = self
            .store
            .lock()
            .instances()?
            .into_iter()
            .map(|item| (item.id, item.name))
            .collect();
        let state = self.clone();
        let usage = tauri::async_runtime::spawn_blocking(move || compute_usage(&root, &names))
            .await
            .context("存储统计任务失败")?;
        *state.storage_cache.lock() = Some((Instant::now(), usage.clone()));
        Ok(usage)
    }

    pub async fn run_console(self: Arc<Self>, id: String, input: String) -> Result<QueryResult> {
        let instance = self.instance(&id)?;
        if instance.status != InstanceStatus::Running {
            bail!("请先启动实例再执行命令");
        }
        let runtime = catalog::runtime_path(&self.root(), &instance.runtime_id);
        let password = credentials::load(&id).context("无法读取实例密码")?;
        crate::console::execute(&instance, &runtime, &password, &input).await
    }
}

fn tail_text(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let mut start = text.len() - limit;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_string()
}

fn compute_usage(root: &Path, names: &HashMap<String, String>) -> StorageUsage {
    let mut runtime_count = 0;
    let mut runtimes = 0;
    if let Ok(entries) = std::fs::read_dir(root.join("runtimes")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                runtime_count += 1;
                runtimes += directory_size(&path);
            }
        }
    }

    let mut instance_count = 0;
    let mut instances = 0;
    let mut instance_bytes = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join("instances")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(folder) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if folder.starts_with('.') {
                continue;
            }
            let bytes = directory_size(&path);
            instances += bytes;
            instance_count += 1;
            instance_bytes.push(InstanceUsage {
                id: folder.to_string(),
                name: names.get(folder).cloned().unwrap_or_else(|| folder.to_string()),
                bytes,
            });
        }
    }
    instance_bytes.sort_by_key(|item| std::cmp::Reverse(item.bytes));

    let downloads = directory_size(&root.join("downloads"));
    let metadata = directory_size(&root.join("metadata"));
    let total = runtimes + instances + downloads + metadata;

    let (disk_total, disk_free) = disk_space(root);

    StorageUsage {
        data_root: root.display().to_string(),
        total,
        runtimes,
        instances,
        downloads,
        metadata,
        instance_bytes,
        runtime_count,
        instance_count,
        disk_total,
        disk_free,
    }
}

fn disk_space(root: &Path) -> (u64, u64) {
    let root_text = root.to_string_lossy().to_lowercase();
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut best: Option<(usize, u64, u64)> = None;
    for disk in disks.iter() {
        let mount = disk.mount_point().to_string_lossy().to_lowercase();
        if root_text.starts_with(&mount)
            && best
                .as_ref()
                .map(|(length, _, _)| mount.len() > *length)
                .unwrap_or(true)
        {
            best = Some((mount.len(), disk.total_space(), disk.available_space()));
        }
    }
    best.map(|(_, total, free)| (total, free)).unwrap_or((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_respects_char_boundaries() {
        let text = "中文日志内容".repeat(1000);
        let tail = tail_text(&text, 64);
        assert!(tail.len() <= 64);
        assert!(tail.is_char_boundary(0));
    }

    #[test]
    fn tail_keeps_short_text() {
        assert_eq!(tail_text("abc", 64), "abc");
    }
}
