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
    ];
    for item in &mut versions {
        item.installed = runtime_path(root, &item.id).join(".ready").is_file();
    }
    let redis_ready = root.join("redis-wsl").join(".ready").is_file();
    versions.push(VersionInfo {
        id: "redis-wsl".into(),
        kind: DatabaseKind::Redis,
        version: "7.x".into(),
        channel: "WSL2 官方源".into(),
        size: 0,
        url: String::new(),
        mirrors: vec![],
        sha256: String::new(),
        installed: redis_ready,
        note: Some("版本由应用专属 WSL2 发行版的官方软件源提供".into()),
    });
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
        assert_eq!(versions.len(), 4);
        assert_eq!(versions[0].kind, DatabaseKind::Mysql);
    }
}
