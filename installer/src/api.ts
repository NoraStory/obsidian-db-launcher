import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface InstallerInfo {
  version: string;
  payloadBytes: number;
  defaultDir: string;
}

export interface InstallResult {
  path: string;
  exe: string;
  version: string;
}

export interface InstallProgress {
  percent: number;
  message: string;
}

export const api = {
  info: () => invoke<InstallerInfo>('info'),
  chooseDir: (current?: string) => invoke<string | null>('choose_dir', { current: current ?? null }),
  install: (target: string, desktop: boolean) => invoke<InstallResult>('install', { target, desktop }),
  launch: (path: string) => invoke<void>('launch_app', { path }),
};

export function onInstallProgress(callback: (progress: InstallProgress) => void) {
  let disposed = false;
  let unlisten = () => {};
  listen<InstallProgress>('install-progress', (event) => callback(event.payload)).then((fn) => {
    if (disposed) fn();
    else unlisten = fn;
  });
  return () => {
    disposed = true;
    unlisten();
  };
}
