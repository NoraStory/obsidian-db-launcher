use anyhow::{Context, Result};

fn entry(id: &str) -> Result<keyring::Entry> {
    keyring::Entry::new("com.obsidian.db.launcher", id).context("无法访问 Windows 凭据保管库")
}

pub fn save(id: &str, password: &str) -> Result<()> {
    entry(id)?
        .set_password(password)
        .context("无法保存数据库密码")
}

pub fn load(id: &str) -> Result<String> {
    entry(id)?
        .get_password()
        .context("凭据保管库中没有该实例的密码")
}

pub fn remove(id: &str) {
    if let Ok(entry) = entry(id) {
        let _ = entry.delete_credential();
    }
}
