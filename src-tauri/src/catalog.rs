use crate::models::{DatabaseKind, VersionInfo};
use std::path::Path;

fn version(
    id: &str,
    kind: DatabaseKind,
    label: &str,
    channel: &str,
    size: u64,
    url: &str,
    sha256: &str,
) -> VersionInfo {
    VersionInfo {
        id: id.into(),
        kind,
        version: label.into(),
        channel: channel.into(),
        size,
        url: url.into(),
        mirrors: vec![],
        sha256: sha256.into(),
        installed: false,
        note: None,
    }
}

pub fn all(root: &Path) -> Vec<VersionInfo> {
    let mut versions = vec![
        version(
            "redis-7.4.11",
            DatabaseKind::Redis,
            "7.4.11",
            "Windows 原生 / MSYS2",
            11495939,
            "https://github.com/redis-windows/redis-windows/releases/download/7.4.11/Redis-7.4.11-Windows-x64-msys2.zip",
            "ec629971d76756dd040204297f1a92f43848e7a5f4862d39426beeafcca2a2a9",
        ),
        version(
            "mysql-8.4.0",
            DatabaseKind::Mysql,
            "8.4.0 LTS",
            "长期支持",
            258946761,
            "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.0-winx64.zip",
            "fb1f0c6cce229be4b3208bec8a605576bb47eabb00512bccbcc4396af332c25c",
        ),
        version(
            "postgres-17.2",
            DatabaseKind::Postgres,
            "17.2",
            "稳定版本",
            311277532,
            "https://get.enterprisedb.com/postgresql/postgresql-17.2-1-windows-x64-binaries.zip",
            "115eb69fa92430f162bdda2eced073b60fed538715fb3a19ce0bb8c2d8738d01",
        ),
        version(
            "mongodb-8.0.4",
            DatabaseKind::Mongodb,
            "8.0.4",
            "稳定版本",
            775797076,
            "https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-8.0.4.zip",
            "65dd03fde4f781e0044e0726f76189f509859db0034da1dffe22a65094144dd9",
        ),
        version(
            "milvus-lite-3.2.2",
            DatabaseKind::Milvus,
            "3.2.2",
            "Milvus Lite / 向量",
            90957082,
            "https://github.com/NoraStory/obsidian-db-launcher/releases/download/v0.1.0/milvus-lite-3.2.2-win64.zip",
            "d2be17e50ba6874b197121b25d3716143bedbfe94a6fcf8d1cf0eda8003a069e",
        ),
        version(
            "meilisearch-1.60.0",
            DatabaseKind::Meilisearch,
            "1.60.0",
            "全文搜索",
            353390592,
            "https://github.com/meilisearch/meilisearch/releases/download/v1.60.0/meilisearch-windows-amd64.exe",
            "139af6b8dfc88ebf1ba25858fba33d4f08c8e076a38bb45c33244a74d3d5bdd9",
        ),
        version(
            "influxdb-3.12.3",
            DatabaseKind::Influxdb,
            "3.12.3",
            "时序 / InfluxDB 3 Core",
            106650828,
            "https://dl.influxdata.com/influxdb/releases/influxdb3-core-3.12.3-windows_amd64.zip",
            "878027bbdaeeca5ea76b48bd6231699bb64276a8cb58e921b5bf2c023cd827e8",
        ),
        version(
            "mariadb-11.4.12",
            DatabaseKind::Mariadb,
            "11.4.12",
            "MySQL 兼容 / LTS",
            94906278,
            "https://archive.mariadb.org/mariadb-11.4.12/winx64-packages/mariadb-11.4.12-winx64.zip",
            "4db7f8003d4a64ac8042b771c6d34ed04c7ffae8cf52775275b72f2bd4dd17a9",
        ),
    ];
    for item in &mut versions {
        item.installed = runtime_path(root, &item.id).join(".ready").is_file();
    }
    if let Some(redis) = versions
        .iter_mut()
        .find(|item| item.kind == DatabaseKind::Redis)
    {
        redis.note = Some("Redis Windows 社区移植版，直接运行 redis-server.exe，不依赖 WSL".into());
    }
    if let Some(milvus) = versions
        .iter_mut()
        .find(|item| item.kind == DatabaseKind::Milvus)
    {
        milvus.note = Some("Milvus Lite 纯 Python 引擎，内置便携 Python 运行时，解压即用".into());
    }
    if let Some(meilisearch) = versions
        .iter_mut()
        .find(|item| item.kind == DatabaseKind::Meilisearch)
    {
        meilisearch.note = Some("官方 Windows 单文件程序，REST API 即开即用".into());
    }
    if let Some(influxdb) = versions
        .iter_mut()
        .find(|item| item.kind == DatabaseKind::Influxdb)
    {
        influxdb.note = Some("InfluxDB 3 Core 时序数据库，官方 Windows 便携包".into());
    }
    versions
}

pub fn find(root: &Path, id: &str) -> Option<VersionInfo> {
    all(root).into_iter().find(|item| item.id == id)
}
pub fn runtime_path(root: &Path, id: &str) -> std::path::PathBuf {
    root.join("runtimes").join(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_deterministic() {
        let root = Path::new("D:\\test");
        let versions = all(root);
        assert_eq!(versions.len(), 8);
        assert_eq!(versions[0].kind, DatabaseKind::Redis);
        assert!(versions
            .iter()
            .any(|item| item.kind == DatabaseKind::Milvus && item.version == "3.2.2"));
    }
}
