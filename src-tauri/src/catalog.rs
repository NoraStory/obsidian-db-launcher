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
        assert_eq!(versions[0].kind, DatabaseKind::Redis);
    }
}
