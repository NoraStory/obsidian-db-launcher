use super::AppState;
use crate::{
    catalog, credentials,
    models::{CreateInstanceInput, DatabaseKind, DbInstance, InstanceStatus},
    ports, process,
};
use anyhow::{bail, Context, Result};
use std::{path::Path, sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex as AsyncMutex;

impl AppState {
    pub fn create(&self, input: CreateInstanceInput) -> Result<()> {
        let name = input.name.trim();
        if name.is_empty() || name.chars().any(char::is_control) || name.len() > 64 {
            bail!("实例名称须为 1–64 个非控制字符");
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
        if input.password.chars().any(char::is_control)
            || (input.password.len() < 8 && !(version.kind.password_optional() && input.password.is_empty()))
        {
            bail!("密码至少 8 位且不能包含换行等控制字符");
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
        let username = if matches!(version.kind, DatabaseKind::Mysql | DatabaseKind::Mariadb) {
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
        if !input.password.is_empty() {
            credentials::save(&id, &input.password)?;
        }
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
        let password = if instance.kind.password_optional() {
            credentials::load(&id).unwrap_or_default()
        } else {
            credentials::load(&id)?
        };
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
        if instance.kind == DatabaseKind::Mariadb && fresh
            && process::health(instance, runtime, Some(password))
                .await
                .is_err()
        {
            process::wait_until_ready(instance, runtime, Some("")).await?;
            process::initialize_mariadb_password(instance, runtime, password).await?;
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
}
