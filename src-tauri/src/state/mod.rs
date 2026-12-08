use crate::{
    models::{DbInstance, InstanceStatus, StorageUsage},
    process::ManagedProcess,
    store::Store,
};
use anyhow::Result;
use parking_lot::{Mutex, RwLock};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex as AsyncMutex;

mod dashboard;
mod downloads;
mod instances;
mod migration;
mod settings;

pub struct AppState {
    pub(crate) root: RwLock<PathBuf>,
    pub(crate) store: Mutex<Store>,
    pub(crate) processes: Arc<Mutex<HashMap<String, Arc<AsyncMutex<ManagedProcess>>>>>,
    pub(crate) operations: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    pub(crate) resume: Mutex<Vec<String>>,
    pub(crate) migration: AsyncMutex<()>,
    pub downloads: Arc<crate::downloader::DownloadManager>,
    pub(crate) storage_cache: Mutex<Option<(Instant, StorageUsage)>>,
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
                let runtime = crate::catalog::runtime_path(&root, &instance.runtime_id);
                let recovered = instance
                    .pid
                    .map(|pid| crate::process::pid_matches(instance, &runtime, pid))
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
            storage_cache: Mutex::new(None),
        })
    }

    pub fn root(&self) -> PathBuf {
        self.root.read().clone()
    }

    pub fn data_root(&self) -> Result<PathBuf> {
        Ok(self.store.lock().settings(&self.root())?.data_root)
    }

    pub fn take_resume(&self) -> Vec<String> {
        std::mem::take(&mut *self.resume.lock())
    }

    pub(crate) fn notify(&self, app: &AppHandle) {
        let _ = app.emit("dashboard-changed", ());
    }

    pub(crate) fn operation(&self, id: &str) -> Arc<AsyncMutex<()>> {
        self.operations
            .lock()
            .entry(id.into())
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    }

    pub(crate) fn instance(&self, id: &str) -> Result<DbInstance> {
        self.store.lock().instance(id)
    }

    pub(crate) fn save(&self, instance: &DbInstance) -> Result<()> {
        self.store.lock().save_instance(instance)
    }

    pub(crate) fn set_status(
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

    pub(crate) fn set_status_no_app(&self, id: &str) -> Result<()> {
        let mut instance = self.instance(id)?;
        instance.status = InstanceStatus::Stopped;
        instance.pid = None;
        self.save(&instance)
    }
}

pub(crate) fn read_log_tail(path: &Path) -> std::io::Result<String> {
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

pub(crate) fn directory_size(root: &Path) -> u64 {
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
    use crate::{
        catalog, credentials,
        models::{CreateInstanceInput, DatabaseKind},
        ports, process,
    };
    use std::time::Duration;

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
        if instance.kind == DatabaseKind::Mysql && fresh
            && process::health(instance, runtime, Some(password))
                .await
                .is_err()
        {
            process::wait_until_ready(instance, runtime, Some("")).await?;
            process::initialize_mysql_password(instance, runtime, password).await?;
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
    #[ignore = "使用预置运行时与真实数据库进程，需显式运行"]
    fn new_databases_real_lifecycle() {
        let root = std::env::var_os("OBSIDIAN_E2E_ROOT")
            .map(PathBuf::from)
            .expect("真实验收需要设置 OBSIDIAN_E2E_ROOT");
        let app = tauri::Builder::default()
            .any_thread()
            .build(tauri::generate_context!())
            .expect("创建 Tauri 验收上下文");
        tauri::async_runtime::block_on(async move {
            let state = Arc::new(AppState::new(root).unwrap());
            let app = app.handle().clone();
            let password = "ObsidianE2e!2026";
            for version_id in [
                "milvus-lite-3.2.2",
                "meilisearch-1.60.0",
                "influxdb-3.12.3",
                "mariadb-11.4.12",
            ] {
                let prefix = format!("验收 {version_id}");
                state
                    .create(CreateInstanceInput {
                        version_id: version_id.into(),
                        name: format!("{prefix} {}", uuid::Uuid::new_v4()),
                        port: 0,
                        username: "root".into(),
                        password: password.into(),
                    })
                    .unwrap();
                let id = state
                    .dashboard()
                    .unwrap()
                    .instances
                    .into_iter()
                    .find(|item| item.runtime_id == version_id && item.name.starts_with(&prefix))
                    .expect("创建验收实例")
                    .id;
                let runtime = catalog::runtime_path(&state.root(), version_id);
                let result: Result<()> = async {
                    state.clone().start(app.clone(), id.clone()).await?;
                    let instance = state.instance(&id)?;
                    assert_eq!(instance.status, InstanceStatus::Running);
                    process::health(&instance, &runtime, Some(password)).await?;
                    state.clone().stop(app.clone(), id.clone()).await?;
                    assert_eq!(state.instance(&id)?.status, InstanceStatus::Stopped);
                    Ok(())
                }
                .await;
                let _ = state.clone().stop(app.clone(), id.clone()).await;
                let _ = state.clone().delete(app.clone(), id).await;
                result.unwrap_or_else(|error| panic!("{version_id} 生命周期失败：{error:#}"));
            }
        });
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
