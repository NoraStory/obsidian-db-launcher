use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// MySQL 8.4 在 Windows 启动时会从可执行文件的 ANSI 路径推导 basedir。
/// 对包含非 ASCII 字符的数据根目录建立同卷目录联接；实际文件仍只位于数据根目录。
#[cfg(windows)]
pub fn mysql_compatible_root(root: &Path) -> Result<PathBuf> {
    if root.as_os_str().to_string_lossy().is_ascii() {
        return Ok(root.to_path_buf());
    }
    let canonical = std::fs::canonicalize(root)
        .with_context(|| format!("无法解析数据根目录：{}", root.display()))?;
    let canonical_text = canonical.to_string_lossy();
    if canonical_text.is_ascii() {
        return Ok(canonical);
    }
    let volume = canonical
        .ancestors()
        .last()
        .context("无法确定数据根目录所在磁盘")?;
    let hash = hex::encode(Sha256::digest(canonical_text.as_bytes()));
    let link = without_verbatim_prefix(&volume.join("ObsidianDBLinks").join(&hash[..20]));
    if link.exists() {
        let actual = std::fs::canonicalize(&link)
            .with_context(|| format!("无法验证 MySQL 兼容目录：{}", link.display()))?;
        if actual != canonical {
            bail!("MySQL 兼容目录指向了其他位置：{}", link.display());
        }
        return Ok(link);
    }
    let parent = link.parent().context("MySQL 兼容目录无效")?;
    std::fs::create_dir_all(parent).context("无法创建 MySQL 兼容目录")?;
    let target = without_verbatim_prefix(&canonical);
    let output = std::process::Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(&link)
        .arg(&target)
        .output()
        .context("无法调用 Windows 目录联接功能")?;
    if !output.status.success() {
        bail!(
            "MySQL 不支持当前中文可执行路径，且无法创建同盘兼容目录：{}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let actual = std::fs::canonicalize(&link).context("MySQL 兼容目录创建后校验失败")?;
    if actual != canonical {
        bail!("MySQL 兼容目录校验失败，已拒绝启动数据库");
    }
    Ok(link)
}

#[cfg(not(windows))]
pub fn mysql_compatible_root(root: &Path) -> Result<PathBuf> {
    Ok(root.to_path_buf())
}

#[cfg(windows)]
fn without_verbatim_prefix(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

#[cfg(test)]
mod tests {
    #[test]
    fn ascii_root_does_not_need_compatibility_link() {
        let root = std::path::Path::new(r"D:\ObsidianData");
        assert_eq!(super::mysql_compatible_root(root).unwrap(), root);
    }
}
