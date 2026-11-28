use crate::{
    backup, catalog, credentials,
    models::*,
    ports,
    process::{self, ManagedProcess},
    store::Store,
};
use anyhow::{bail, Context, Result};
use parking_lot::{Mutex, RwLock};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex as AsyncMutex;

pub struct AppState {
    root: RwLock<PathBuf>,
    store: Mutex<Store>,
    processes: Arc<Mutex<HashMap<String, Arc<AsyncMutex<ManagedProcess>>>>>,
    operations: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    resume: Mutex<Vec<String>>,
    migration: AsyncMutex<()>,
    pub downloads: Arc<crate::downloader::DownloadManager>,
}

impl AppState {
    pub fn new(root: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&root)?;
        let store = Store::open(&root)?;
        let mut instances = store.instances()?;
        let mut previously_running = Vec::new();
        for instance in &mut instances {
            if instance.status == InstanceStatus::Running {
                previously_running.push(instance.id.clone());
                let runtime = catalog::runtime_path(&root, &instance.runtime_id);
                let recovered = instance
                    .pid
                    .map(|pid| process::pid_matches(instance, &runtime, pid))
                    .unwrap_or(false);
                if recovered {
                    instance.last_error = None;
                } else {
                    instance.status = InstanceStatus::Stopped;
                    instance.pid = None;
                    instance.last_error = Some("上次数据库进程已退出，可安全重新启动".into());
                }
                store.save_instance(instance)?;
            } else if instance.status != InstanceStatus::Stopped {
                instance.status = InstanceStatus::Stopped;
                instance.pid = None;
                instance.last_error = Some("上次操作被启动器中断，请检查日志后重试".into());
                store.save_instance(instance)?;
            }
        }
        let resume = if store.settings(&root)?.auto_start {
            previously_running
        } else {
            Vec::new()
        };
        Ok(Self {
            root: RwLock::new(root),
            store: Mutex::new(store),
            processes: Arc::new(Mutex::new(HashMap::new())),
            operations: Mutex::new(HashMap::new()),
            downloads: Arc::new(crate::downloader::DownloadManager::new()),
            resume: Mutex::new(resume),
            migration: AsyncMutex::new(()),
        })
    }
    pub fn root(&self) -> PathBuf {
        self.root.read().clone()
    }
    pub fn take_resume(&self) -> Vec<String> {
        std::mem::take(&mut *self.resume.lock())
    }
    fn notify(&self, app: &AppHandle) {
        let _ = app.emit("dashboard-changed", ());
    }
    fn operation(&self, id: &str) -> Arc<AsyncMutex<()>> {
        self.operations
            .lock()
            .entry(id.into())
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    }
    fn instance(&self, id: &str) -> Result<DbInstance> {
        self.store.lock().instance(id)
    }
    fn save(&self, instance: &DbInstance) -> Result<()> {
        self.store.lock().save_instance(instance)
    }
    fn set_status(
        &self,
        id: &str,
        status: InstanceStatus,
        error: Option<String>,
        app: &AppHandle,
    ) -> Result<DbInstance> {
        let mut instance = self.instance(id)?;
        instance.status = status;
        instance.last_error = error;
        if instance.status != InstanceStatus::Running {
            instance.uptime_seconds = 0;
            instance.memory_bytes = 0;
        }
        self.save(&instance)?;
        self.notify(app);
        Ok(instance)
    }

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

    pub async fn install(self: Arc<Self>, app: AppHandle, version_id: String) -> Result<String> {
        let version = catalog::find(&self.root(), &version_id).context("版本不存在")?;
        if version.installed {
            return Ok("已安装".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let manager = self.downloads.clone();
        let root = self.root();
        let task_id = id.clone();
        tauri::async_runtime::spawn(async move {
            let _ = manager.install_with_id(app, root, version, task_id).await;
        });
        Ok(id)
    }

    pub async fn resume_download(self: Arc<Self>, app: AppHandle, id: String) -> Result<String> {
        let task = self
            .downloads
            .list()
            .into_iter()
            .find(|task| task.id == id)
            .context("下载任务不存在")?;
        if !matches!(task.status.as_str(), "paused" | "cancelled" | "failed") {
            bail!("仅暂停、取消或失败的任务可以继续下载");
        }
        let version = catalog::find(&self.root(), &task.version_id).context("版本不存在")?;
        if version.installed {
            return Ok(id);
        }
        let manager = self.downloads.clone();
        let root = self.root();
        let task_id = id.clone();
        tauri::async_runtime::spawn(async move {
            let _ = manager.install_with_id(app, root, version, task_id).await;
        });
        Ok(id)
    }
    pub fn create(&self, input: CreateInstanceInput) -> Result<()> {
        let name = input.name.trim();
        if name.is_empty() || name.chars().any(char::is_control) || name.len() > 64 {
            bail!("实例名称须为 1–64 个非控制字符");
        }
        if input.password.len() < 8 || input.password.chars().any(char::is_control) {
            bail!("密码至少 8 位且不能包含换行等控制字符");
        }
        if input.username.is_empty()
            || !input
                .username
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            bail!("账号只能包含英文字母、数字和下划线");
        }
        let version = catalog::find(&self.root(), &input.version_id).context("版本不存在")?;
        if !version.installed {
            bail!("请先安装并校验该数据库运行时");
        }
        let instances = self.store.lock().instances()?;
        if instances
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(name))
        {
            bail!("实例名称已存在");
        }
        let port = if input.port == 0 {
            ports::next_available(version.kind, &instances)?
        } else {
            input.port
        };
        ports::validate(port, &instances, None)?;
        let id = uuid::Uuid::new_v4().to_string();
        let root = self.root().join("instances").join(&id);
        for folder in ["data", "config", "logs", "tmp"] {
            std::fs::create_dir_all(root.join(folder))?;
        }
        let username = if version.kind == DatabaseKind::Mysql {
            "root".into()
        } else {
            input.username
        };
        let instance = DbInstance {
            id: id.clone(),
            name: name.into(),
            kind: version.kind,
            version: version.version,
            runtime_id: version.id,
            port,
            username,
            status: InstanceStatus::Stopped,
            root,
            pid: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            last_error: None,
            uptime_seconds: 0,
            memory_bytes: 0,
            started_at: None,
        };
        credentials::save(&id, &input.password)?;
        if let Err(error) = self.save(&instance) {
            credentials::remove(&id);
            let _ = std::fs::remove_dir_all(&instance.root);
            return Err(error);
        }
        Ok(())
    }

    pub async fn start(self: Arc<Self>, app: AppHandle, id: String) -> Result<()> {
        let lock = self.operation(&id);
        let _guard = lock.lock().await;
        let mut instance = self.instance(&id)?;
        if instance.status == InstanceStatus::Running {
            return Ok(());
        }
        ports::validate(instance.port, &self.store.lock().instances()?, Some(&id))?;
        let password = credentials::load(&id)?;
        instance = self.set_status(&id, InstanceStatus::Starting, None, &app)?;
        let runtime = catalog::runtime_path(&self.root(), &instance.runtime_id);
        let result = self
            .start_inner(&app, &mut instance, &runtime, &password)
            .await;
        if let Err(error) = result {
            self.kill_process(&id).await;
            let _ = self.set_status(
                &id,
                InstanceStatus::Error,
                Some(process::redact(&error.to_string())),
                &app,
            );
            return Err(error);
        }
        instance.status = InstanceStatus::Running;
        instance.last_error = None;
        instance.started_at = Some(chrono::Utc::now());
        instance.pid = self.processes.lock().get(&id).and(instance.pid);
        self.save(&instance)?;
        self.notify(&app);
        self.monitor(app, id);
        Ok(())
    }

    async fn start_inner(
        &self,
        _app: &AppHandle,
        instance: &mut DbInstance,
        runtime: &Path,
        password: &str,
    ) -> Result<()> {
        let fresh = !instance.root.join("config").join(".initialized").exists();
        process::initialize(instance, runtime, password).await?;
        if instance.kind == DatabaseKind::Mongodb && fresh {
            let mut temporary = process::spawn(instance, runtime, true).await?;
            process::wait_until_ready(instance, runtime, None).await?;
            process::mongo_bootstrap(instance, password).await?;
            process::mongo_shutdown_bootstrap(instance).await;
            let _ = tokio::time::timeout(Duration::from_secs(15), temporary.child.wait()).await;
            if temporary.child.try_wait()?.is_none() {
                temporary.child.kill().await?;
            }
        }
        let managed = process::spawn(instance, runtime, false).await?;
        instance.pid = managed.child.id();
        self.processes
            .lock()
            .insert(instance.id.clone(), Arc::new(AsyncMutex::new(managed)));
        if instance.kind == DatabaseKind::Mysql && fresh {
            // 改密成功但初始化标记尚未写入时，重试必须接受已保存的新密码。
            if process::health(instance, runtime, Some(password))
                .await
                .is_err()
            {
                process::wait_until_ready(instance, runtime, Some("")).await?;
                process::initialize_mysql_password(instance, runtime, password).await?;
            }
        }
        process::wait_until_ready(instance, runtime, Some(password)).await?;
        std::fs::write(instance.root.join("config").join(".initialized"), "ok\n")?;
        Ok(())
    }

    fn monitor(self: &Arc<Self>, app: AppHandle, id: String) {
        let state = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(2)).await;
                if state
                    .instance(&id)
                    .map(|i| i.status != InstanceStatus::Running)
                    .unwrap_or(true)
                {
                    break;
                }
                let process = state.processes.lock().get(&id).cloned();
                let exited = match process {
                    Some(process) => process.lock().await.child.try_wait().ok().flatten(),
                    None => None,
                };
                if let Some(status) = exited {
                    state.processes.lock().remove(&id);
                    let _ = state.set_status(
                        &id,
                        InstanceStatus::Error,
                        Some(format!("数据库进程意外退出（{status}），请检查日志")),
                        &app,
                    );
                    break;
                }
                let _ = app.emit("dashboard-changed", ());
            }
        });
    }

    async fn kill_process(&self, id: &str) {
        let process = self.processes.lock().remove(id);
        if let Some(process) = process {
            let mut process = process.lock().await;
            let _ = process.child.kill().await;
        } else if let Ok(instance) = self.instance(id) {
            // 启动器重开后没有 Child 句柄，仍可在核验 PID 身份后清理残留进程。
            if let Some(pid) = instance.pid {
                let runtime = catalog::runtime_path(&self.root(), &instance.runtime_id);
                if process::pid_matches(&instance, &runtime, pid) {
                    let system = sysinfo::System::new_all();
                    if let Some(process) = system.process(sysinfo::Pid::from_u32(pid)) {
                        let _ = process.kill();
                    }
                }
            }
        }
    }
    pub async fn stop(self: Arc<Self>, app: AppHandle, id: String) -> Result<()> {
        let lock = self.operation(&id);
        let _guard = lock.lock().await;
        let instance = self.instance(&id)?;
        if instance.status == InstanceStatus::Stopped {
            return Ok(());
        }
        let instance = self.set_status(&id, InstanceStatus::Stopping, None, &app)?;
        let password = credentials::load(&id).unwrap_or_default();
        process::graceful_stop(
            &instance,
            &catalog::runtime_path(&self.root(), &instance.runtime_id),
            &password,
        )
        .await;
        let process = self.processes.lock().remove(&id);
        if let Some(process) = process {
            let mut process = process.lock().await;
            if tokio::time::timeout(Duration::from_secs(20), process.child.wait())
                .await
                .is_err()
            {
                process.child.kill().await?;
            }
        }
        self.set_status(&id, InstanceStatus::Stopped, None, &app)?;
        Ok(())
    }

    pub async fn delete(self: Arc<Self>, app: AppHandle, id: String) -> Result<()> {
        if self.instance(&id)?.status != InstanceStatus::Stopped {
            self.clone().stop(app.clone(), id.clone()).await?;
        }
        let lock = self.operation(&id);
        let _guard = lock.lock().await;
        let instance = self.instance(&id)?;
        let root = self.root();
        let relative = instance
            .root
            .strip_prefix(root.join("instances"))
            .context("拒绝删除实例根目录之外的路径")?;
        if relative.components().count() != 1 {
            bail!("实例目录校验失败");
        }
        std::fs::remove_dir_all(&instance.root).context("无法删除实例目录，请确认文件未被占用")?;
        self.store.lock().delete_instance(&id)?;
        credentials::remove(&id);
        self.notify(&app);
        Ok(())
    }

    pub async fn change_port(self: Arc<Self>, app: AppHandle, id: String, port: u16) -> Result<()> {
        let was_running = self.instance(&id)?.status == InstanceStatus::Running;
        // 在停止当前实例之前先拒绝明显无效的端口，避免参数错误造成不必要的中断。
        ports::validate(port, &self.store.lock().instances()?, Some(&id))?;
        if was_running {
            self.clone().stop(app.clone(), id.clone()).await?;
        }
        let lock = self.operation(&id);
        let _guard = lock.lock().await;
        let old = self.instance(&id)?;
        ports::validate(port, &self.store.lock().instances()?, Some(&id))?;
        let mut changed = old.clone();
        changed.port = port;
        self.save(&changed)?;
        if was_running {
            drop(_guard);
            if let Err(error) = self.clone().start(app.clone(), id.clone()).await {
                self.save(&old)?;
                self.clone().start(app, id).await.ok();
                return Err(error.context("新端口启动失败，已回滚旧端口"));
            }
        } else {
            self.notify(&app);
        }
        Ok(())
    }

    pub async fn change_password(
        self: Arc<Self>,
        app: AppHandle,
        id: String,
        old: String,
        new: String,
    ) -> Result<()> {
        if new.len() < 8 || new.chars().any(char::is_control) {
            bail!("新密码至少 8 位且不能包含控制字符");
        }
        let lock = self.operation(&id);
        let _guard = lock.lock().await;
        let instance = self.instance(&id)?;
        if instance.status != InstanceStatus::Running {
            bail!("请先启动实例再修改密码");
        }
        let runtime = catalog::runtime_path(&self.root(), &instance.runtime_id);
        process::change_password(&instance, &runtime, &old, &new).await?;
        credentials::save(&id, &new)?;
        self.notify(&app);
        Ok(())
    }

    pub async fn export_backup(
        self: Arc<Self>,
        id: String,
        destination: PathBuf,
    ) -> Result<backup::BackupInfo> {
        let lock = self.operation(&id);
        let _guard = lock.lock().await;
        let instance = self.instance(&id)?;
        if instance.status != InstanceStatus::Stopped {
            bail!("请先正常停止实例，再导出一致性备份");
        }
        let relative = instance.root.strip_prefix(self.root().join("instances"))
            .context("实例目录不在受管数据根目录内")?;
        if relative.components().count() != 1 { bail!("实例目录校验失败"); }
        tauri::async_runtime::spawn_blocking(move || backup::export(&instance, &destination))
            .await
            .context("备份任务执行失败")?
    }

    pub async fn import_backup(
        self: Arc<Self>,
        app: AppHandle,
        input: ImportInstanceInput,
    ) -> Result<()> {
        let _migration = self.migration.lock().await;
        let name = input.name.trim();
        if name.is_empty() || name.chars().any(char::is_control) || name.len() > 64 {
            bail!("实例名称须为 1–64 个非控制字符");
        }
        if input.password.len() < 8 || input.password.chars().any(char::is_control) {
            bail!("原管理员密码至少 8 位且不能包含控制字符");
        }
        let info = backup::inspect(&input.archive_path)?;
        let version = catalog::find(&self.root(), &info.runtime_id)
            .context("备份所需的数据库版本不在当前目录中")?;
        if !version.installed {
            bail!("请先安装并校验 {} {} 运行时", info.kind.folder(), info.version);
        }
        if version.kind != info.kind { bail!("备份类型与运行时不匹配"); }
        let instances = self.store.lock().instances()?;
        if instances.iter().any(|item| item.name.eq_ignore_ascii_case(name)) {
            bail!("实例名称已存在，请使用其他名称");
        }
        let port = if input.port == 0 { ports::next_available(info.kind, &instances)? } else { input.port };
        ports::validate(port, &instances, None)?;
        let id = uuid::Uuid::new_v4().to_string();
        let instances_root = self.root().join("instances");
        std::fs::create_dir_all(&instances_root)?;
        let staging = instances_root.join(format!(".restoring-{id}"));
        let final_root = instances_root.join(&id);
        let archive = input.archive_path.clone();
        let restore_staging = staging.clone();
        let restore_result = tauri::async_runtime::spawn_blocking(move || {
            let result = backup::restore(&archive, &restore_staging);
            if result.is_err() { let _ = std::fs::remove_dir_all(&restore_staging); }
            result
        }).await.context("恢复任务执行失败")?;
        restore_result?;
        for folder in ["config", "logs", "tmp"] {
            if let Err(error) = std::fs::create_dir_all(staging.join(folder)) {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(error.into());
            }
        }
        std::fs::rename(&staging, &final_root).context("无法发布恢复后的实例目录")?;
        let instance = DbInstance {
            id: id.clone(), name: name.into(), kind: info.kind, version: info.version,
            runtime_id: info.runtime_id, port, username: info.username,
            status: InstanceStatus::Stopped, root: final_root, pid: None,
            created_at: chrono::Utc::now().to_rfc3339(), last_error: None,
            uptime_seconds: 0, memory_bytes: 0, started_at: None,
        };
        let configured = (|| -> Result<()> {
            if instance.kind == DatabaseKind::Redis {
                process::write_redis_config(&instance, &input.password)?;
            } else {
                process::write_config(&instance, &catalog::runtime_path(&self.root(), &instance.runtime_id), false)?;
            }
            std::fs::write(instance.root.join("config").join(".initialized"), chrono::Utc::now().to_rfc3339())?;
            credentials::save(&id, &input.password)?;
            if let Err(error) = self.save(&instance) {
                credentials::remove(&id);
                return Err(error);
            }
            Ok(())
        })();
        if let Err(error) = configured {
            credentials::remove(&id);
            let _ = std::fs::remove_dir_all(&instance.root);
            return Err(error.context("导入配置失败，已清理未完成的实例"));
        }
        self.notify(&app);
        Ok(())
    }
    pub fn instance_for_export(&self, id: &str) -> Result<DbInstance> {
        self.instance(id)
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
        const LIMIT: usize = 512 * 1024;
        if text.len() > LIMIT {
            let mut start = text.len() - LIMIT;
            while !text.is_char_boundary(start) {
                start += 1;
            }
            text = text[start..].into();
        }
        Ok(process::redact(&text))
    }

    pub fn uninstall_runtime(&self, app: &AppHandle, version_id: String) -> Result<()> {
        let _version = catalog::find(&self.root(), &version_id).context("版本不存在")?;
        let references: Vec<_> = self
            .store
            .lock()
            .instances()?
            .into_iter()
            .filter(|instance| instance.runtime_id == version_id)
            .collect();
        if !references.is_empty() {
            bail!(
                "该运行时仍被 {} 个实例使用，请先删除相关实例",
                references.len()
            );
        }
        let runtime = catalog::runtime_path(&self.root(), &version_id);
        let relative = runtime.strip_prefix(self.root().join("runtimes"))?;
        if relative.components().count() != 1 || !runtime.join(".ready").is_file() {
            bail!("运行时目录未通过安全校验");
        }
        std::fs::remove_dir_all(runtime).context("无法删除运行时，请确认文件未被占用")?;
        self.notify(app);
        Ok(())
    }
    pub fn save_settings(&self, settings: AppSettings) -> Result<()> {
        let old_root = self.root();
        if settings.data_root != old_root {
            if !self.store.lock().instances()?.is_empty() {
                bail!("已有实例时不能直接切换数据根目录，请先导出并迁移实例");
            }
            std::fs::create_dir_all(&settings.data_root)?;
            let store = Store::open(&settings.data_root)?;
            store.save_settings(&settings)?;
            *self.store.lock() = store;
            *self.root.write() = settings.data_root;
        } else {
            self.store.lock().save_settings(&settings)?;
        }
        Ok(())
    }

    pub async fn stop_all(&self) {
        let ids: Vec<_> = self
            .store
            .lock()
            .instances()
            .unwrap_or_default()
            .into_iter()
            .filter(|i| i.status == InstanceStatus::Running)
            .map(|i| i.id)
            .collect();
        for id in ids {
            if let Ok(instance) = self.instance(&id) {
                let password = credentials::load(&id).unwrap_or_default();
                process::graceful_stop(
                    &instance,
                    &catalog::runtime_path(&self.root(), &instance.runtime_id),
                    &password,
                )
                .await;
                self.kill_process(&id).await;
                let _ = self.set_status_no_app(&id);
            }
        }
    }
    fn set_status_no_app(&self, id: &str) -> Result<()> {
        let mut instance = self.instance(id)?;
        instance.status = InstanceStatus::Stopped;
        instance.pid = None;
        self.save(&instance)
    }
}

fn read_log_tail(path: &Path) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    const LIMIT: u64 = 2 * 1024 * 1024;
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    if length > LIMIT {
        file.seek(SeekFrom::End(-(LIMIT as i64)))?;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
fn directory_size(root: &Path) -> u64 {
    fn walk(path: &Path, total: &mut u64) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_file() {
                *total += meta.len();
            } else if meta.is_dir() && !meta.is_symlink() {
                walk(&entry.path(), total);
            }
        }
    }
    let mut total = 0;
    walk(root, &mut total);
    total
}

#[cfg(test)]
mod e2e_tests {
    use super::*;

    fn context() -> (PathBuf, String, String) {
        let root = std::env::var_os("OBSIDIAN_E2E_ROOT")
            .map(PathBuf::from)
            .expect("真实验收需要设置 OBSIDIAN_E2E_ROOT");
        let password =
            std::env::var("OBSIDIAN_E2E_PASSWORD").expect("真实验收需要设置 OBSIDIAN_E2E_PASSWORD");
        let new_password = std::env::var("OBSIDIAN_E2E_NEW_PASSWORD")
            .expect("真实验收需要设置 OBSIDIAN_E2E_NEW_PASSWORD");
        (root, password, new_password)
    }

    async fn spawn_initialized(
        instance: &mut DbInstance,
        runtime: &Path,
        password: &str,
    ) -> Result<ManagedProcess> {
        let fresh = !instance.root.join("config").join(".initialized").exists();
        process::initialize(instance, runtime, password).await?;
        if instance.kind == DatabaseKind::Mongodb && fresh {
            let mut temporary = process::spawn(instance, runtime, true).await?;
            process::wait_until_ready(instance, runtime, None).await?;
            process::mongo_bootstrap(instance, password).await?;
            process::mongo_shutdown_bootstrap(instance).await;
            let _ = tokio::time::timeout(Duration::from_secs(15), temporary.child.wait()).await;
            if temporary.child.try_wait()?.is_none() {
                temporary.child.kill().await?;
            }
        }
        let managed = process::spawn(instance, runtime, false).await?;
        instance.pid = managed.child.id();
        if instance.kind == DatabaseKind::Mysql && fresh {
            if process::health(instance, runtime, Some(password))
                .await
                .is_err()
            {
                process::wait_until_ready(instance, runtime, Some("")).await?;
                process::initialize_mysql_password(instance, runtime, password).await?;
            }
        }
        process::wait_until_ready(instance, runtime, Some(password)).await?;
        std::fs::write(instance.root.join("config").join(".initialized"), "ok\n")?;
        Ok(managed)
    }

    async fn stop_managed(
        instance: &DbInstance,
        runtime: &Path,
        password: &str,
        managed: &mut ManagedProcess,
    ) {
        process::graceful_stop(instance, runtime, password).await;
        let _ = tokio::time::timeout(Duration::from_secs(20), managed.child.wait()).await;
        if managed.child.try_wait().ok().flatten().is_none() {
            let _ = managed.child.kill().await;
        }
    }

    async fn lifecycle(version_id: &str, prefix: &str) {
        let (root, password, new_password) = context();
        assert!(
            catalog::find(&root, version_id).unwrap().installed,
            "请先安装并校验运行时"
        );
        let state = Arc::new(AppState::new(root).unwrap());
        state
            .create(CreateInstanceInput {
                version_id: version_id.into(),
                name: format!("{prefix} 验收 {}", uuid::Uuid::new_v4()),
                port: 0,
                username: "obsidian_admin".into(),
                password: password.clone(),
            })
            .unwrap();
        let mut instance = state
            .dashboard()
            .unwrap()
            .instances
            .into_iter()
            .find(|item| item.runtime_id == version_id && item.name.starts_with(prefix))
            .expect("创建验收实例");
        let runtime = catalog::runtime_path(&state.root(), version_id);
        let mut managed = spawn_initialized(&mut instance, &runtime, &password)
            .await
            .unwrap();
        let result: Result<()> = async {
            process::health(&instance, &runtime, Some(&password)).await?;
            process::change_password(&instance, &runtime, &password, &new_password).await?;
            assert!(
                process::health(&instance, &runtime, Some(&password))
                    .await
                    .is_err(),
                "旧密码必须失效"
            );
            process::health(&instance, &runtime, Some(&new_password)).await?;
            credentials::save(&instance.id, &new_password)?;
            stop_managed(&instance, &runtime, &new_password, &mut managed).await;
            let original_port = instance.port;
            instance.port = ports::next_available(instance.kind, &state.store.lock().instances()?)?;
            managed = spawn_initialized(&mut instance, &runtime, &new_password).await?;
            assert_ne!(original_port, instance.port);
            process::health(&instance, &runtime, Some(&new_password)).await?;
            let blocker = std::net::TcpListener::bind(("127.0.0.1", original_port))?;
            assert!(ports::validate(
                original_port,
                &state.store.lock().instances()?,
                Some(&instance.id)
            )
            .is_err());
            drop(blocker);
            Ok(())
        }
        .await;
        stop_managed(&instance, &runtime, &new_password, &mut managed).await;
        result.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "使用官方包和真实数据库进程，需显式运行"]
    async fn postgres_real_lifecycle() {
        lifecycle("postgres-17.2", "PostgreSQL").await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "使用官方包和真实数据库进程，需显式运行"]
    async fn mongodb_real_lifecycle() {
        lifecycle("mongodb-8.0.4", "MongoDB").await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "使用官方包和真实数据库进程，需显式运行"]
    async fn mysql_real_lifecycle() {
        lifecycle("mysql-8.4.0", "MySQL").await;
    }

    #[test]
    #[ignore = "使用真实 Tauri 状态与两个 MySQL 实例，需显式运行"]
    fn mysql_state_real_lifecycle() {
        let (root, password, new_password) = context();
        let app = tauri::Builder::default()
            .any_thread()
            .build(tauri::generate_context!())
            .expect("创建 Tauri 验收上下文");
        tauri::async_runtime::block_on(async move {
            let state = Arc::new(AppState::new(root).unwrap());
            let app = app.handle().clone();
            let mut ids = Vec::new();
            for name in ["MySQL 状态甲", "MySQL 状态 乙"] {
                state
                    .create(CreateInstanceInput {
                        version_id: "mysql-8.4.0".into(),
                        name: format!("{name} {}", uuid::Uuid::new_v4()),
                        port: 0,
                        username: "root".into(),
                        password: password.clone(),
                    })
                    .unwrap();
                ids.push(
                    state
                        .dashboard()
                        .unwrap()
                        .instances
                        .into_iter()
                        .find(|item| item.name.starts_with(name))
                        .unwrap()
                        .id,
                );
            }
            let result: Result<()> = async {
                state.clone().start(app.clone(), ids[0].clone()).await?;
                state.clone().start(app.clone(), ids[1].clone()).await?;
                let first = state.instance(&ids[0])?;
                let second = state.instance(&ids[1])?;
                assert_ne!(first.port, second.port);
                let runtime = catalog::runtime_path(&state.root(), "mysql-8.4.0");
                tokio::try_join!(
                    process::health(&first, &runtime, Some(&password)),
                    process::health(&second, &runtime, Some(&password)),
                )?;
                state
                    .clone()
                    .change_password(
                        app.clone(),
                        ids[0].clone(),
                        password.clone(),
                        new_password.clone(),
                    )
                    .await?;
                assert!(process::health(&first, &runtime, Some(&password))
                    .await
                    .is_err());
                process::health(&first, &runtime, Some(&new_password)).await?;
                let original = first.port;
                let next = ports::next_available(first.kind, &state.store.lock().instances()?)?;
                state
                    .clone()
                    .change_port(app.clone(), ids[0].clone(), next)
                    .await?;
                process::health(&state.instance(&ids[0])?, &runtime, Some(&new_password)).await?;
                let blocker = std::net::TcpListener::bind(("127.0.0.1", original))?;
                assert!(state
                    .clone()
                    .change_port(app.clone(), ids[0].clone(), original)
                    .await
                    .is_err());
                drop(blocker);
                let restored = state.instance(&ids[0])?;
                assert_eq!(restored.port, next);
                assert_eq!(restored.status, InstanceStatus::Running);
                process::health(&restored, &runtime, Some(&new_password)).await?;
                Ok(())
            }
            .await;
            for id in &ids {
                let _ = state.clone().stop(app.clone(), id.clone()).await;
            }
            result.unwrap();
        });
    }
}
