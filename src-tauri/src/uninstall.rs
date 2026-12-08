use anyhow::{Context, Result};
use std::{
    os::windows::process::CommandExt,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

/// 生成并启动一个独立的清理脚本。
/// 脚本会等待当前应用退出后，再删除快捷方式、注册表、安装目录，
/// 并根据参数决定是否删除数据库数据目录。
pub fn schedule(install_dir: &Path, data_root: &Path, delete_data: bool) -> Result<()> {
    let script = script(install_dir, data_root, delete_data, std::process::id());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("obsidian-uninstall-{stamp}.ps1"));
    std::fs::write(&path, script).context("无法写入卸载清理脚本")?;

    Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&path)
        .creation_flags(0x08000000)
        .spawn()
        .context("无法启动卸载清理进程")?;
    Ok(())
}

pub fn script(install_dir: &Path, data_root: &Path, delete_data: bool, pid: u32) -> String {
    let template = r#"$ErrorActionPreference = 'SilentlyContinue'
$log = Join-Path $env:TEMP 'obsidian-uninstall.log'
function Write-Log([string]$message) {
  $line = (Get-Date).ToString('s') + '  ' + $message
  Add-Content -Path $log -Value $line -Encoding UTF8
}
$install = '__INSTALL__'
$data = '__DATA__'
$deleteData = __DELETE__
$appPid = __PID__
Write-Log "等待应用退出：$appPid"
for ($i = 0; $i -lt 240; $i++) {
  if (-not (Get-Process -Id $appPid -ErrorAction SilentlyContinue)) { break }
  Start-Sleep -Milliseconds 250
}
Write-Log '应用已退出，开始清理'
$desktop = [Environment]::GetFolderPath('Desktop')
$programs = [Environment]::GetFolderPath('Programs')
if ($desktop) { Remove-Item (Join-Path $desktop 'Obsidian DB.lnk') -Force }
if ($programs) { Remove-Item (Join-Path $programs 'Obsidian DB.lnk') -Force }
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ObsidianDB' -Recurse -Force
$dataInsideInstall = $false
if ($data -and $install -and ($data -ne $install)) {
  $dataInsideInstall = $data.StartsWith($install, [StringComparison]::OrdinalIgnoreCase)
}
if ($deleteData -and $data -and ($data -ne $install)) {
  $marker = Join-Path $data 'metadata\launcher.db'
  $instances = Join-Path $data 'instances'
  if ((Test-Path $marker) -or (Test-Path $instances)) {
    Write-Log "删除数据库数据：$data"
    for ($i = 0; $i -lt 24; $i++) {
      Remove-Item $data -Recurse -Force
      if (-not (Test-Path $data)) { break }
      Start-Sleep -Milliseconds 250
    }
    if (Test-Path $data) { Write-Log '数据库数据仍有残留，请手动删除' } else { Write-Log '数据库数据已删除' }
  } else {
    Write-Log "跳过数据删除：未找到 Obsidian DB 数据标记 - $data"
  }
} else {
  Write-Log "保留数据库数据：$data"
}
if ((-not $deleteData) -and $dataInsideInstall) {
  Write-Log "保留安装目录内的数据文件夹，仅清理应用文件：$install"
  Get-ChildItem -LiteralPath $install -Force | Where-Object { $_.FullName -ne $data } | ForEach-Object {
    Remove-Item $_.FullName -Recurse -Force
  }
  if (Test-Path (Join-Path $install 'obsidian-db.exe')) { Write-Log '应用文件仍有残留，请手动删除' } else { Write-Log '卸载完成，数据已保留' }
} else {
  Write-Log "删除安装目录：$install"
  for ($i = 0; $i -lt 40; $i++) {
    Remove-Item $install -Recurse -Force
    if (-not (Test-Path $install)) { break }
    Start-Sleep -Milliseconds 250
  }
  if (Test-Path $install) { Write-Log '安装目录仍有残留，请手动删除' } else { Write-Log '卸载完成' }
}
Remove-Item $MyInvocation.MyCommand.Path -Force
"#;

    template
        .replace("__INSTALL__", &ps_path(install_dir))
        .replace("__DATA__", &ps_path(data_root))
        .replace("__DELETE__", if delete_data { "$true" } else { "$false" })
        .replace("__PID__", &pid.to_string())
}

fn ps_path(path: &Path) -> String {
    path.display().to_string().replace('\'', "''")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_data_by_default() {
        let text = script(
            Path::new("C:\\Apps\\Obsidian DB"),
            Path::new("C:\\Users\\me\\AppData\\Local\\ObsidianDB\\Data"),
            false,
            42,
        );
        assert!(text.contains("$deleteData = $false"));
        assert!(text.contains("$appPid = 42"));
        assert!(text.contains("C:\\Apps\\Obsidian DB"));
        assert!(text.contains("Obsidian DB.lnk"));
    }

    #[test]
    fn quotes_single_quotes_in_paths() {
        let text = script(Path::new("C:\\O'Brien"), Path::new("C:\\Data"), true, 7);
        assert!(text.contains("C:\\O''Brien"));
    }

    #[test]
    fn keeps_data_folder_inside_install_dir() {
        let text = script(
            Path::new("C:\\Apps\\Obsidian DB"),
            Path::new("C:\\Apps\\Obsidian DB\\data"),
            false,
            3,
        );
        assert!(text.contains("$dataInsideInstall = $data.StartsWith($install"));
        assert!(text.contains("Where-Object { $_.FullName -ne $data }"));
    }
}
