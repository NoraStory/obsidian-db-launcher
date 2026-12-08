import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { demoApi, demoListen } from './demo';
import type {
  AppSettings,
  BackupInfo,
  CreateInstanceInput,
  DashboardData,
  ImportInstanceInput,
  LogSource,
  LogTail,
  QueryResult,
  StorageUsage,
  UninstallInfo,
} from '../types';

export const isDesktop = '__TAURI_INTERNALS__' in window;

export interface LauncherApi {
  dashboard(): Promise<DashboardData>;
  install(versionId: string): Promise<string>;
  uninstallRuntime(versionId: string): Promise<void>;
  cancelDownload(id: string): Promise<void>;
  pauseDownload(id: string): Promise<void>;
  resumeDownload(id: string): Promise<void>;
  create(input: CreateInstanceInput): Promise<void>;
  start(id: string): Promise<void>;
  stop(id: string): Promise<void>;
  stopAll(): Promise<void>;
  remove(id: string): Promise<void>;
  changePort(id: string, port: number): Promise<void>;
  changePassword(id: string, oldPassword: string, newPassword: string): Promise<void>;
  logs(id: string): Promise<string>;
  logTail(id: string, source: LogSource): Promise<LogTail>;
  exportDiagnostics(id: string): Promise<boolean>;
  exportInstance(id: string): Promise<boolean>;
  chooseBackup(): Promise<BackupInfo | null>;
  importInstance(input: ImportInstanceInput): Promise<void>;
  saveSettings(settings: AppSettings): Promise<void>;
  chooseDataRoot(): Promise<string | null>;
  storageUsage(force?: boolean): Promise<StorageUsage>;
  revealPassword(id: string): Promise<string>;
  runConsole(id: string, input: string): Promise<QueryResult>;
  startupMode(): Promise<'normal' | 'uninstall'>;
  uninstallInfo(): Promise<UninstallInfo>;
  uninstall(deleteData: boolean): Promise<void>;
  quitApp(): Promise<void>;
}

const desktopApi: LauncherApi = {
  dashboard: () => invoke('get_dashboard'),
  install: (versionId) => invoke('install_runtime', { versionId }),
  uninstallRuntime: async (versionId) => { await invoke('uninstall_runtime', { versionId }); },
  cancelDownload: async (id) => { await invoke('cancel_download', { id }); },
  pauseDownload: async (id) => { await invoke('pause_download', { id }); },
  resumeDownload: async (id) => { await invoke('resume_download', { id }); },
  create: async (input) => { await invoke('create_instance', { input }); },
  start: async (id) => { await invoke('start_instance', { id }); },
  stop: async (id) => { await invoke('stop_instance', { id }); },
  stopAll: async () => { await invoke('stop_all_instances'); },
  remove: async (id) => { await invoke('delete_instance', { id }); },
  changePort: async (id, port) => { await invoke('change_port', { id, port }); },
  changePassword: async (id, oldPassword, newPassword) => { await invoke('change_password', { id, oldPassword, newPassword }); },
  logs: (id) => invoke('get_logs', { id }),
  logTail: (id, source) => invoke('log_tail', { id, source }),
  exportDiagnostics: (id) => invoke('export_diagnostics', { id }),
  exportInstance: (id) => invoke('export_instance', { id }),
  chooseBackup: () => invoke('choose_backup'),
  importInstance: async (input) => { await invoke('import_instance', { input }); },
  saveSettings: async (settings) => { await invoke('save_settings', { settings }); },
  chooseDataRoot: () => invoke('choose_data_root'),
  storageUsage: (force) => invoke('storage_usage', { force: force ?? null }),
  revealPassword: (id) => invoke('reveal_password', { id }),
  runConsole: (id, input) => invoke('run_console', { id, input }),
  startupMode: () => invoke('startup_mode'),
  uninstallInfo: () => invoke('uninstall_info'),
  uninstall: async (deleteData) => { await invoke('uninstall', { deleteData }); },
  quitApp: async () => { await invoke('quit_app'); },
};

export const api = isDesktop ? desktopApi : demoApi;

export function onDashboardChanged(callback: () => void): () => void {
  if (!isDesktop) return demoListen(callback);
  let disposed = false;
  let unlisten = () => {};
  listen('dashboard-changed', callback).then((fn) => {
    if (disposed) fn(); else unlisten = fn;
  });
  return () => { disposed = true; unlisten(); };
}
