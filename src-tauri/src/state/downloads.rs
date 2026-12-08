use super::AppState;
use crate::catalog;
use anyhow::{bail, Context, Result};
use std::sync::Arc;
use tauri::AppHandle;

impl AppState {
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
}
