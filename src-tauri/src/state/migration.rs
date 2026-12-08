use super::AppState;
use crate::{
    backup, catalog, credentials,
    models::{DatabaseKind, DbInstance, ImportInstanceInput, InstanceStatus},
    ports, process,
};
use anyhow::{bail, Context, Result};
use std::path::PathBuf;

impl AppState {
    pub async fn export_backup(
        self: std::sync::Arc<Self>,
        id: String,
        destination: PathBuf,
    ) -> Result<backup::BackupInfo> {
        let lock = self.operation(&id);
        let _guard = lock.lock().await;
        let instance = self.instance(&id)?;
        if instance.status != InstanceStatus::Stopped {
            bail!("请先正常停止实例，再导出一致性备份");
        }
        let relative = instance
            .root
            .strip_prefix(self.root().join("instances"))
            .context("实例目录不在受管数据根目录内")?;
        if relative.components().count() != 1 {
            bail!("实例目录校验失败");
        }
        tauri::async_runtime::spawn_blocking(move || backup::export(&instance, &destination))
            .await
            .context("备份任务执行失败")?
    }

    pub async fn import_backup(
        self: std::sync::Arc<Self>,
        app: tauri::AppHandle,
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
        if version.kind != info.kind {
            bail!("备份类型与运行时不匹配");
        }
        let instances = self.store.lock().instances()?;
        if instances
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(name))
        {
            bail!("实例名称已存在，请使用其他名称");
        }
        let port = if input.port == 0 {
            ports::next_available(info.kind, &instances)?
        } else {
            input.port
        };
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
            if result.is_err() {
                let _ = std::fs::remove_dir_all(&restore_staging);
            }
            result
        })
        .await
        .context("恢复任务执行失败")?;
        restore_result?;
        for folder in ["config", "logs", "tmp"] {
            if let Err(error) = std::fs::create_dir_all(staging.join(folder)) {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(error.into());
            }
        }
        std::fs::rename(&staging, &final_root).context("无法发布恢复后的实例目录")?;
        let instance = DbInstance {
            id: id.clone(),
            name: name.into(),
            kind: info.kind,
            version: info.version,
            runtime_id: info.runtime_id,
            port,
            username: info.username,
            status: InstanceStatus::Stopped,
            root: final_root,
            pid: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            last_error: None,
            uptime_seconds: 0,
            memory_bytes: 0,
            started_at: None,
        };
        let configured = (|| -> Result<()> {
            if instance.kind == DatabaseKind::Redis {
                process::write_redis_config(&instance, &input.password)?;
            } else {
                process::write_config(
                    &instance,
                    &catalog::runtime_path(&self.root(), &instance.runtime_id),
                    false,
                )?;
            }
            std::fs::write(
                instance.root.join("config").join(".initialized"),
                chrono::Utc::now().to_rfc3339(),
            )?;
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

    pub fn uninstall_runtime(&self, app: &tauri::AppHandle, version_id: String) -> Result<()> {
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
}
