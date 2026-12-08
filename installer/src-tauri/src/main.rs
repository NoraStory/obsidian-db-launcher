#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

const VERSION: &str = "0.1.0";
const APP_EXE: &str = "obsidian-db.exe";
const PAYLOAD: &[u8] = include_bytes!("../../../src-tauri/target/release/obsidian-db.exe");
const UNINSTALLER: &[u8] =
    include_bytes!("../../uninstaller/target/release/obsidian-db-uninstaller.exe");

type Result<T> = std::result::Result<T, String>;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct InstallerInfo {
    version: String,
    payload_bytes: u64,
    default_dir: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct InstallResult {
    path: String,
    exe: String,
    version: String,
}

#[derive(Serialize, Clone)]
struct InstallProgress {
    percent: u8,
    message: String,
}

fn default_dir() -> String {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|profile| PathBuf::from(profile).join("AppData").join("Local"))
        })
        .unwrap_or_else(std::env::temp_dir);
    base.join("Programs").join("Obsidian DB").display().to_string()
}

#[tauri::command]
fn info() -> InstallerInfo {
    InstallerInfo {
        version: VERSION.into(),
        payload_bytes: PAYLOAD.len() as u64,
        default_dir: default_dir(),
    }
}

#[tauri::command]
fn choose_dir(app: AppHandle, current: Option<String>) -> Option<String> {
    let mut dialog = app.dialog().file();
    if let Some(current) = current.filter(|value| Path::new(value).is_dir()) {
        dialog = dialog.set_directory(PathBuf::from(current));
    }
    dialog
        .blocking_pick_folder()
        .and_then(|path| path.into_path().ok())
        .map(|path| path.display().to_string())
}

#[tauri::command]
async fn install(app: AppHandle, target: String, desktop: bool) -> Result<InstallResult> {
    let directory = PathBuf::from(target.trim());
    if directory.as_os_str().is_empty() {
        return Err("请选择安装目录".into());
    }
    if !directory.is_absolute() {
        return Err("安装目录必须是绝对路径".into());
    }
    if directory.parent().is_none() {
        return Err("不能直接安装到磁盘根目录".into());
    }

    let progress_app = app.clone();
    let exe = tauri::async_runtime::spawn_blocking(move || {
        install_to(&directory, desktop, |percent, message| {
            let _ = progress_app.emit(
                "install-progress",
                InstallProgress {
                    percent,
                    message: message.into(),
                },
            );
        })
    })
    .await
    .map_err(|error| format!("安装任务执行失败：{error}"))??;

    Ok(InstallResult {
        path: exe
            .parent()
            .map(|path| path.display().to_string())
            .unwrap_or_default(),
        exe: exe.display().to_string(),
        version: VERSION.into(),
    })
}

#[tauri::command]
fn launch_app(path: String) -> Result<()> {
    Command::new(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("无法启动 Obsidian DB：{error}"))
}

fn install_to<F>(directory: &Path, desktop: bool, report: F) -> Result<PathBuf>
where
    F: Fn(u8, &str),
{
    report(8, "正在准备安装目录");
    fs::create_dir_all(directory).map_err(|error| format!("无法创建安装目录：{error}"))?;

    let probe = directory.join(".obsidian-write-test");
    fs::write(&probe, b"ok").map_err(|error| format!("安装目录不可写：{error}"))?;
    let _ = fs::remove_file(&probe);

    report(24, "正在写入应用文件");
    let exe = directory.join(APP_EXE);
    let temporary = directory.join(format!(".{APP_EXE}.tmp"));
    fs::write(&temporary, PAYLOAD).map_err(|error| format!("写入应用文件失败：{error}"))?;
    if exe.exists() {
        if let Err(error) = fs::remove_file(&exe) {
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "无法替换旧版本，请先退出正在运行的 Obsidian DB：{error}"
            ));
        }
    }
    fs::rename(&temporary, &exe).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        format!("发布应用文件失败：{error}")
    })?;

    report(42, "正在安装卸载入口");
    let uninstaller = directory.join("Uninstall.exe");
    let uninstaller_temporary = directory.join(".Uninstall.exe.tmp");
    fs::write(&uninstaller_temporary, UNINSTALLER)
        .map_err(|error| format!("写入卸载入口失败：{error}"))?;
    if uninstaller.exists() {
        if let Err(error) = fs::remove_file(&uninstaller) {
            let _ = fs::remove_file(&uninstaller_temporary);
            return Err(format!("无法替换旧版卸载入口：{error}"));
        }
    }
    fs::rename(&uninstaller_temporary, &uninstaller).map_err(|error| {
        let _ = fs::remove_file(&uninstaller_temporary);
        format!("发布卸载入口失败：{error}")
    })?;

    report(55, "正在写入安装清单");
    let installed_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let manifest = serde_json::json!({
        "application": "obsidian-db",
        "version": VERSION,
        "installedAt": installed_at,
        "installer": "obsidian-db-setup"
    });
    fs::write(
        directory.join("install.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("写入安装清单失败：{error}"))?;

    report(72, "正在注册卸载信息");
    run_powershell(&setup_script(&exe, directory, desktop))?;

    report(100, "安装完成");
    Ok(exe)
}

fn setup_script(exe: &Path, directory: &Path, desktop: bool) -> String {
    let template = r#"$ErrorActionPreference = 'Stop'
$exe = '__EXE__'
$dir = '__DIR__'
$uninstaller = Join-Path $dir 'Uninstall.exe'
$desktop = __DESKTOP__
$ws = New-Object -ComObject WScript.Shell
function New-Shortcut([string]$folder) {
  if ([string]::IsNullOrWhiteSpace($folder)) { return }
  $sc = $ws.CreateShortcut((Join-Path $folder 'Obsidian DB.lnk'))
  $sc.TargetPath = $exe
  $sc.WorkingDirectory = $dir
  $sc.IconLocation = "$exe,0"
  $sc.Description = 'Obsidian DB 本地数据库工作台'
  $sc.Save()
}
if ($desktop) { New-Shortcut ([Environment]::GetFolderPath('Desktop')) }
New-Shortcut ([Environment]::GetFolderPath('Programs'))
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ObsidianDB'
New-Item -Path $key -Force | Out-Null
New-ItemProperty -Path $key -Name 'DisplayName' -Value 'Obsidian DB' -PropertyType String -Force | Out-Null
New-ItemProperty -Path $key -Name 'DisplayVersion' -Value '0.1.0' -PropertyType String -Force | Out-Null
New-ItemProperty -Path $key -Name 'Publisher' -Value 'NoraStory' -PropertyType String -Force | Out-Null
New-ItemProperty -Path $key -Name 'InstallLocation' -Value $dir -PropertyType String -Force | Out-Null
New-ItemProperty -Path $key -Name 'DisplayIcon' -Value "$exe,0" -PropertyType String -Force | Out-Null
$uninstallCommand = '"' + $uninstaller + '"'
New-ItemProperty -Path $key -Name 'UninstallString' -Value $uninstallCommand -PropertyType String -Force | Out-Null
New-ItemProperty -Path $key -Name 'QuietUninstallString' -Value ($uninstallCommand + ' --silent') -PropertyType String -Force | Out-Null
New-ItemProperty -Path $key -Name 'NoModify' -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $key -Name 'NoRepair' -Value 1 -PropertyType DWord -Force | Out-Null
$size = [int]([math]::Ceiling((Get-Item $exe).Length / 1KB))
New-ItemProperty -Path $key -Name 'EstimatedSize' -Value $size -PropertyType DWord -Force | Out-Null
"#;

    template
        .replace("__EXE__", &ps_path(exe))
        .replace("__DIR__", &ps_path(directory))
        .replace("__DESKTOP__", if desktop { "$true" } else { "$false" })
}

fn ps_path(path: &Path) -> String {
    path.display().to_string().replace('\'', "''")
}

fn run_powershell(script: &str) -> Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let script_path = std::env::temp_dir().join(format!("obsidian-setup-{stamp}.ps1"));
    fs::write(&script_path, script).map_err(|error| format!("无法写入安装脚本：{error}"))?;

    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .creation_flags(0x08000000)
        .output()
        .map_err(|error| format!("无法运行 Windows 安装脚本：{error}"))?;
    let _ = fs::remove_file(&script_path);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() { stdout } else { stderr };
        return Err(format!(
            "创建快捷方式或注册卸载信息失败：{}",
            detail.trim()
        ));
    }
    Ok(())
}

fn silent_install(args: &[String]) {
    let mut directory: Option<String> = None;
    let mut desktop = true;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--dir" if index + 1 < args.len() => {
                directory = Some(args[index + 1].clone());
                index += 2;
            }
            "--no-desktop" => {
                desktop = false;
                index += 1;
            }
            _ => index += 1,
        }
    }
    let Some(directory) = directory else {
        eprintln!("用法：obsidian-db-installer --silent --dir <安装目录> [--no-desktop]");
        std::process::exit(2);
    };
    match install_to(Path::new(&directory), desktop, |_, _| {}) {
        Ok(exe) => println!("{}", exe.display()),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|argument| argument == "--silent") {
        silent_install(&args);
        return;
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![info, choose_dir, install, launch_app])
        .build(tauri::generate_context!())
        .expect("无法启动 Obsidian DB 安装程序")
        .run(|_, _| {});
}
