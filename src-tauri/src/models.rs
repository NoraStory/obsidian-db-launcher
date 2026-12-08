use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DatabaseKind {
    Mysql,
    Postgres,
    Mongodb,
    Redis,
    Milvus,
    Meilisearch,
    Influxdb,
    Mariadb,
}

impl DatabaseKind {
    pub fn folder(self) -> &'static str {
        match self {
            Self::Mysql => "mysql",
            Self::Postgres => "postgres",
            Self::Mongodb => "mongodb",
            Self::Redis => "redis",
            Self::Milvus => "milvus",
            Self::Meilisearch => "meilisearch",
            Self::Influxdb => "influxdb",
            Self::Mariadb => "mariadb",
        }
    }
    pub fn default_port(self) -> u16 {
        match self {
            Self::Mysql | Self::Mariadb => 3306,
            Self::Postgres => 5432,
            Self::Mongodb => 27017,
            Self::Redis => 6379,
            Self::Milvus => 19530,
            Self::Meilisearch => 7700,
            Self::Influxdb => 8181,
        }
    }
    /// 这些数据库没有账号密码概念，或密码仅作为可选的访问密钥。
    pub fn password_optional(self) -> bool {
        matches!(
            self,
            Self::Milvus | Self::Meilisearch | Self::Influxdb
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub id: String,
    pub kind: DatabaseKind,
    pub version: String,
    pub channel: String,
    pub size: u64,
    pub url: String,
    pub mirrors: Vec<String>,
    pub sha256: String,
    pub installed: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstanceStatus {
    Stopped,
    Installing,
    Starting,
    Running,
    Stopping,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbInstance {
    pub id: String,
    pub name: String,
    pub kind: DatabaseKind,
    pub version: String,
    #[serde(default)]
    pub runtime_id: String,
    pub port: u16,
    pub username: String,
    pub status: InstanceStatus,
    pub root: PathBuf,
    pub pid: Option<u32>,
    pub created_at: String,
    pub last_error: Option<String>,
    pub uptime_seconds: u64,
    pub memory_bytes: u64,
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTask {
    pub id: String,
    pub version_id: String,
    pub name: String,
    pub status: String,
    pub downloaded: u64,
    pub total: u64,
    pub speed: u64,
    pub source: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub data_root: PathBuf,
    pub download_source: String,
    pub auto_start: bool,
    pub minimize_to_tray: bool,
    pub reduced_effects: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInstanceInput {
    pub version_id: String,
    pub name: String,
    pub port: u16,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportInstanceInput {
    pub archive_path: PathBuf,
    pub name: String,
    pub port: u16,
    pub password: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardData {
    pub instances: Vec<DbInstance>,
    pub versions: Vec<VersionInfo>,
    pub downloads: Vec<DownloadTask>,
    pub settings: AppSettings,
    pub data_root_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogTail {
    pub content: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceUsage {
    pub id: String,
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    pub data_root: String,
    pub total: u64,
    pub runtimes: u64,
    pub instances: u64,
    pub downloads: u64,
    pub metadata: u64,
    pub instance_bytes: Vec<InstanceUsage>,
    pub runtime_count: usize,
    pub instance_count: usize,
    pub disk_total: u64,
    pub disk_free: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub affected: Option<u64>,
    pub elapsed_ms: u64,
    pub truncated: bool,
    pub message: Option<String>,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallInfo {
    pub install_dir: String,
    pub install_bytes: u64,
    pub data_root: String,
    pub data_bytes: u64,
    pub data_exists: bool,
    pub version: String,
}
