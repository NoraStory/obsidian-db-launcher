#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backup;
mod catalog;
mod console;
mod credentials;
mod diagnostics;
mod downloader;
mod models;
mod native_path;
mod ports;
mod process;
mod state;
mod store;

use models::{
    AppSettings, CreateInstanceInput, DashboardData, ImportInstanceInput, LogTail, QueryResult,
    StorageUsage,
};
use state::AppState;
use std::{path::PathBuf, sync::Arc};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, State, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;

type Result<T> = std::result::Result<T, String>;
fn error(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[tauri::command]
fn get_dashboard(state: State<'_, Arc<AppState>>) -> Result<DashboardData> {
    state.dashboard().map_err(error)
}
#[tauri::command]
async fn install_runtime(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    version_id: String,
) -> Result<String> {
    state
        .inner()
        .clone()
        .install(app, version_id)
        .await
        .map_err(error)
}
#[tauri::command]
fn cancel_download(state: State<'_, Arc<AppState>>, id: String) {
    state.downloads.cancel(&id);
}
#[tauri::command]
fn pause_download(state: State<'_, Arc<AppState>>, id: String) {
    state.downloads.pause(&id);
}
#[tauri::command]
async fn resume_download(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<String> {
    state
        .inner()
        .clone()
        .resume_download(app, id)
        .await
        .map_err(error)
}
#[tauri::command]
fn create_instance(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    input: CreateInstanceInput,
) -> Result<()> {
    state.create(input).map_err(error)?;
    let _ = app.emit("dashboard-changed", ());
    Ok(())
}
#[tauri::command]
async fn start_instance(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<()> {
    state.inner().clone().start(app, id).await.map_err(error)
}
#[tauri::command]
async fn stop_instance(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<()> {
    state.inner().clone().stop(app, id).await.map_err(error)
}
#[tauri::command]
async fn delete_instance(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<()> {
    state.inner().clone().delete(app, id).await.map_err(error)
}
#[tauri::command]
async fn change_port(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
    port: u16,
) -> Result<()> {
    state
        .inner()
        .clone()
        .change_port(app, id, port)
        .await
        .map_err(error)
}
#[tauri::command]
async fn change_password(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
    old_password: String,
    new_password: String,
) -> Result<()> {
    state
        .inner()
        .clone()
        .change_password(app, id, old_password, new_password)
        .await
        .map_err(error)
}
#[tauri::command]
fn get_logs(state: State<'_, Arc<AppState>>, id: String) -> Result<String> {
    state.logs(&id).map_err(error)
}
#[tauri::command]
fn uninstall_runtime(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    version_id: String,
) -> Result<()> {
    state.uninstall_runtime(&app, version_id).map_err(error)
}
#[tauri::command]
fn export_diagnostics(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<bool> {
    let suggested = format!("obsidian-diagnostic-{id}.zip");
    let Some(destination) = app
        .dialog()
        .file()
        .set_file_name(suggested)
        .blocking_save_file()
        .and_then(|path| path.into_path().ok())
    else {
        return Ok(false);
    };
    diagnostics::export_instance(&state, &id, &destination).map_err(error)?;
    Ok(true)
}
#[tauri::command]
async fn export_instance(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<bool> {
    let suggested = format!("obsidian-backup-{id}.zip");
    let Some(destination) = app.dialog().file()
        .add_filter("Obsidian DB 备份", &["zip"])
        .set_file_name(suggested)
        .blocking_save_file()
        .and_then(|path| path.into_path().ok())
    else { return Ok(false); };
    state.inner().clone().export_backup(id, destination).await.map_err(error)?;
    Ok(true)
}

#[tauri::command]
fn choose_backup(app: AppHandle) -> Result<Option<backup::BackupInfo>> {
    let Some(path) = app.dialog().file()
        .add_filter("Obsidian DB 备份", &["zip"])
        .blocking_pick_file()
        .and_then(|path| path.into_path().ok())
    else { return Ok(None); };
    backup::inspect(&path).map(Some).map_err(error)
}

#[tauri::command]
async fn import_instance(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    input: ImportInstanceInput,
) -> Result<()> {
    state.inner().clone().import_backup(app, input).await.map_err(error)
}
#[tauri::command]
fn save_settings(state: State<'_, Arc<AppState>>, settings: AppSettings) -> Result<()> {
    state.save_settings(settings).map_err(error)
}
#[tauri::command]
fn choose_data_root(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|path| path.into_path().ok())
        .map(|path| path.display().to_string())
}

#[tauri::command]
fn log_tail(state: State<'_, Arc<AppState>>, id: String, source: String) -> Result<LogTail> {
    state.log_tail(&id, &source).map_err(error)
}

#[tauri::command]
async fn storage_usage(
    state: State<'_, Arc<AppState>>,
    force: Option<bool>,
) -> Result<StorageUsage> {
    state
        .inner()
        .clone()
        .storage_usage(force.unwrap_or(false))
        .await
        .map_err(error)
}

#[tauri::command]
fn reveal_password(state: State<'_, Arc<AppState>>, id: String) -> Result<String> {
    state.reveal_password(&id).map_err(error)
}

#[tauri::command]
async fn run_console(
    state: State<'_, Arc<AppState>>,
    id: String,
    input: String,
) -> Result<QueryResult> {
    state
        .inner()
        .clone()
        .run_console(id, input)
        .await
        .map_err(error)
}

#[tauri::command]
async fn stop_all_instances(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<()> {
    state.inner().clone().stop_all().await;
    let _ = app.emit("dashboard-changed", ());
    Ok(())
}

use tauri::Emitter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let root = std::env::var_os("OBSIDIAN_DATA_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let base = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            base.join("ObsidianDB").join("Data")
        });
    let state = Arc::new(AppState::new(root).expect("无法初始化本地数据目录"));
    let exit_state = state.clone();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .setup(|app| {
            let show = MenuItem::with_id(app, "show", "打开工作台", true, None::<&str>)?;
            let stop = MenuItem::with_id(app, "stop", "停止全部实例", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &stop, &quit])?;
            let mut tray = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .tooltip("Obsidian DB · 本地数据库工作台")
                .show_menu_on_left_click(false);
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            let resume_state = app.state::<Arc<AppState>>().inner().clone();
            let resume_app = app.handle().clone();
            let ids = resume_state.take_resume();
            if !ids.is_empty() {
                tauri::async_runtime::spawn(async move {
                    for id in ids {
                        let _ = resume_state.clone().start(resume_app.clone(), id).await;
                    }
                });
            }
            if let Some(window) = app.get_webview_window("main") {
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let minimize = app_handle
                            .state::<Arc<AppState>>()
                            .dashboard()
                            .map(|d| d.settings.minimize_to_tray)
                            .unwrap_or(true);
                        if minimize {
                            api.prevent_close();
                            if let Some(window) = app_handle.get_webview_window("main") {
                                let _ = window.hide();
                            }
                        }
                    }
                });
            }
            Ok(())
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
            "stop" => {
                let state = app.state::<Arc<AppState>>().inner().clone();
                tauri::async_runtime::spawn(async move {
                    state.stop_all().await;
                });
            }
            "quit" => {
                let running = app
                    .state::<Arc<AppState>>()
                    .dashboard()
                    .map(|data| {
                        data.instances
                            .iter()
                            .filter(|instance| instance.status == models::InstanceStatus::Running)
                            .map(|instance| instance.name.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                if running.is_empty()
                    || app
                        .dialog()
                        .message(format!(
                            "退出将停止以下实例：\n{}\n\n确定全部停止并退出吗？",
                            running.join("、")
                        ))
                        .title("退出 Obsidian DB")
                        .kind(tauri_plugin_dialog::MessageDialogKind::Warning)
                        .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel)
                        .blocking_show()
                {
                    app.exit(0);
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard,
            install_runtime,
            cancel_download,
            pause_download,
            resume_download,
            create_instance,
            start_instance,
            stop_instance,
            delete_instance,
            change_port,
            change_password,
            get_logs,
            uninstall_runtime,
            export_diagnostics,
            export_instance,
            choose_backup,
            import_instance,
            save_settings,
            choose_data_root,
            log_tail,
            storage_usage,
            reveal_password,
            run_console,
            stop_all_instances
        ])
        .build(tauri::generate_context!())
        .expect("无法启动 Obsidian DB")
        .run(move |_app, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                tauri::async_runtime::block_on(exit_state.stop_all());
            }
        });
}
