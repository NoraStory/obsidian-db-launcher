use crate::models::{AppSettings, DbInstance};
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use std::path::{Path, PathBuf};

pub struct Store {
    connection: Connection,
}

fn migrate_instance(mut instance: DbInstance) -> DbInstance {
    if instance.kind == crate::models::DatabaseKind::Redis && instance.runtime_id == "redis-wsl" {
        instance.runtime_id = "redis-7.4.11".into();
        instance.version = "7.4.11".into();
        instance.status = crate::models::InstanceStatus::Stopped;
        instance.pid = None;
        instance.started_at = None;
        instance.last_error = None;
    }
    instance
}

impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        let metadata = root.join("metadata");
        std::fs::create_dir_all(&metadata).context("无法创建元数据目录")?;
        let connection = Connection::open(metadata.join("launcher.db"))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.execute_batch("CREATE TABLE IF NOT EXISTS instances (id TEXT PRIMARY KEY, payload TEXT NOT NULL, updated_at TEXT NOT NULL); CREATE TABLE IF NOT EXISTS settings (id INTEGER PRIMARY KEY CHECK(id=1), payload TEXT NOT NULL);")?;
        Ok(Self { connection })
    }

    pub fn instances(&self) -> Result<Vec<DbInstance>> {
        let mut statement = self
            .connection
            .prepare("SELECT payload FROM instances ORDER BY updated_at DESC")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        let mut result = Vec::new();
        for row in rows {
            let instance: DbInstance = serde_json::from_str(&row?)?;
            result.push(migrate_instance(instance));
        }
        Ok(result)
    }

    pub fn instance(&self, id: &str) -> Result<DbInstance> {
        let payload: Option<String> = self
            .connection
            .query_row("SELECT payload FROM instances WHERE id=?1", [id], |row| {
                row.get(0)
            })
            .optional()?;
        let payload = payload.context("实例不存在")?;
        Ok(migrate_instance(serde_json::from_str(&payload)?))
    }

    pub fn save_instance(&self, instance: &DbInstance) -> Result<()> {
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute("INSERT INTO instances(id,payload,updated_at) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload,updated_at=excluded.updated_at", rusqlite::params![instance.id, serde_json::to_string(instance)?, chrono::Utc::now().to_rfc3339()])?;
        transaction.commit()?;
        Ok(())
    }

    pub fn delete_instance(&self, id: &str) -> Result<()> {
        self.connection
            .execute("DELETE FROM instances WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn settings(&self, root: &Path) -> Result<AppSettings> {
        let payload: Option<String> = self
            .connection
            .query_row("SELECT payload FROM settings WHERE id=1", [], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(payload
            .map(|value| serde_json::from_str(&value))
            .transpose()?
            .unwrap_or_else(|| AppSettings {
                data_root: PathBuf::from(root),
                download_source: "auto".into(),
                auto_start: false,
                minimize_to_tray: true,
                reduced_effects: false,
            }))
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        self.connection.execute("INSERT INTO settings(id,payload) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload", [serde_json::to_string(settings)?])?;
        Ok(())
    }
}
