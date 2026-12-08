use super::AppState;
use crate::{models::AppSettings, store::Store};
use anyhow::{bail, Result};

impl AppState {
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
            *self.storage_cache.lock() = None;
        } else {
            self.store.lock().save_settings(&settings)?;
        }
        Ok(())
    }
}
