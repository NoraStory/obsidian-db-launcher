import type {
  AppSettings,
  CreateInstanceInput,
  DbInstance,
  InstanceUsage,
  LogTail,
  StorageUsage,
  VersionInfo,
} from '../types';
import type { LauncherApi } from './api';

const versions: VersionInfo[] = [
  { id: 'mysql-8.4.0', kind: 'mysql', version: '8.4.0 LTS', channel: '长期支持', size: 258_946_761, url: '', mirrors: [], sha256: '', installed: true },
  { id: 'postgres-17.2', kind: 'postgres', version: '17.2', channel: '稳定版本', size: 311_277_532, url: '', mirrors: [], sha256: '', installed: true },
  { id: 'mongodb-8.0.4', kind: 'mongodb', version: '8.0.4', channel: '稳定版本', size: 775_797_076, url: '', mirrors: [], sha256: '', installed: true },
  { id: 'redis-7.4.11', kind: 'redis', version: '7.4.11', channel: 'Windows 原生', size: 11_495_939, url: '', mirrors: [], sha256: '', installed: false, note: '直接运行 redis-server.exe，不依赖 WSL' },
];

const instances: DbInstance[] = [
  { id: 'demo-mysql', name: '商城开发库', kind: 'mysql', version: '8.4.0 LTS', runtimeId: 'mysql-8.4.0', port: 3306, username: 'root', status: 'running', root: 'D:\\DBLauncherData\\instances\\demo-mysql', pid: 12648, createdAt: new Date().toISOString(), uptimeSeconds: 7462, memoryBytes: 486_000_000 },
  { id: 'demo-pg', name: '数据分析', kind: 'postgres', version: '17.2', runtimeId: 'postgres-17.2', port: 5433, username: 'postgres', status: 'running', root: 'D:\\DBLauncherData\\instances\\demo-pg', pid: 8932, createdAt: new Date().toISOString(), uptimeSeconds: 1328, memoryBytes: 182_000_000 },
  { id: 'demo-mongo', name: '内容服务', kind: 'mongodb', version: '8.0.4', runtimeId: 'mongodb-8.0.4', port: 27017, username: 'root', status: 'stopped', root: 'D:\\DBLauncherData\\instances\\demo-mongo', createdAt: new Date().toISOString(), uptimeSeconds: 0, memoryBytes: 0 },
];

let settings: AppSettings = { dataRoot: 'D:\\DBLauncherData', downloadSource: 'auto', autoStart: false, minimizeToTray: true, reducedEffects: false };
const listeners = new Set<() => void>();
const notify = () => listeners.forEach((listener) => listener());
const delay = (ms = 500) => new Promise((resolve) => setTimeout(resolve, ms));

function storage(): StorageUsage {
  const instanceBytes: InstanceUsage[] = instances.map((item) => ({ id: item.id, name: item.name, bytes: item.memoryBytes ? 640_000_000 : 96_000_000 }));
  const runtimeCount = versions.filter((item) => item.installed).length;
  return {
    dataRoot: settings.dataRoot,
    total: 3_842_000_000,
    runtimes: 2_100_000_000,
    instances: 1_500_000_000,
    downloads: 200_000_000,
    metadata: 42_000_000,
    instanceBytes,
    runtimeCount,
    instanceCount: instances.length,
    diskTotal: 1_000_204_886_016,
    diskFree: 642_000_000_000,
  };
}

export const demoApi: LauncherApi = {
  dashboard: async () => ({ instances: structuredClone(instances), versions: structuredClone(versions), downloads: [], settings: structuredClone(settings), dataRootBytes: 3_842_000_000 }),
  uninstallRuntime: async (versionId) => { if (instances.some((item) => item.runtimeId === versionId)) throw new Error('该运行时仍被实例使用'); const item = versions.find((v) => v.id === versionId); if (item) item.installed = false; notify(); },
  install: async (versionId) => { await delay(); const item = versions.find((v) => v.id === versionId); if (item) item.installed = true; notify(); return versionId; },
  cancelDownload: async () => { notify(); },
  pauseDownload: async () => { notify(); },
  resumeDownload: async () => { notify(); },
  create: async (input: CreateInstanceInput) => {
    await delay();
    const version = versions.find((item) => item.id === input.versionId);
    if (!version) throw new Error('版本不存在');
    instances.push({ id: `demo-${Date.now()}`, name: input.name, kind: version.kind, version: version.version, runtimeId: version.id, port: input.port, username: input.username, status: 'stopped', root: `${settings.dataRoot}\\instances\\demo`, createdAt: new Date().toISOString(), uptimeSeconds: 0, memoryBytes: 0 });
    notify();
  },
  start: async (id) => { const item = instances.find((v) => v.id === id); if (!item) return; item.status = 'starting'; notify(); await delay(); item.status = 'running'; item.pid = 10000 + Math.floor(Math.random() * 800); item.memoryBytes = 220_000_000; item.uptimeSeconds = 60; notify(); },
  stop: async (id) => { const item = instances.find((v) => v.id === id); if (!item) return; item.status = 'stopping'; notify(); await delay(); item.status = 'stopped'; item.pid = undefined; item.memoryBytes = 0; item.uptimeSeconds = 0; notify(); },
  stopAll: async () => { await delay(); instances.forEach((item) => { item.status = 'stopped'; item.pid = undefined; item.memoryBytes = 0; }); notify(); },
  remove: async (id) => { await delay(); const index = instances.findIndex((v) => v.id === id); if (index >= 0) instances.splice(index, 1); notify(); },
  changePort: async (id, port) => { await delay(); const item = instances.find((v) => v.id === id); if (item) item.port = port; notify(); },
  changePassword: async () => { await delay(); },
  logs: async (id) => { const item = instances.find((v) => v.id === id); return `[2026-11-28T09:42:12] [Obsidian] 实例 ${item?.name ?? id} 运行正常\n[2026-11-28T09:42:12] [Server] ready for connections\n[2026-11-28T09:42:12] [Network] listening on 127.0.0.1:${item?.port}`; },
  logTail: async (id, source): Promise<LogTail> => {
    const item = instances.find((v) => v.id === id);
    const content = source === 'launcher'
      ? `[Obsidian] 正在读取 ${item?.name ?? id} 的启动器输出\n[Obsidian] 进程守护已连接`
      : `[Server] ready for connections\n[Network] listening on 127.0.0.1:${item?.port}`;
    return { content, size: content.length };
  },
  exportDiagnostics: async () => true,
  exportInstance: async () => { await delay(); return true; },
  chooseBackup: async () => ({ path: 'D:\\Backups\\obsidian-backup.zip', name: '内容服务', kind: 'mongodb', version: '8.0.4', runtimeId: 'mongodb-8.0.4', username: 'root', exportedAt: new Date().toISOString(), fileCount: 128, totalBytes: 82_400_000 }),
  importInstance: async (input) => { await delay(); const info = versions.find((item) => item.id === 'mongodb-8.0.4')!; instances.push({ id: `demo-import-${Date.now()}`, name: input.name, kind: info.kind, version: info.version, runtimeId: info.id, port: input.port || 27018, username: 'root', status: 'stopped', root: `${settings.dataRoot}\\instances\\imported`, createdAt: new Date().toISOString(), uptimeSeconds: 0, memoryBytes: 0 }); notify(); },
  saveSettings: async (next) => { settings = structuredClone(next); notify(); },
  chooseDataRoot: async () => null,
  storageUsage: async () => storage(),
  revealPassword: async () => { throw new Error('浏览器预览模式不会读取真实密码，请在桌面应用中查看'); },
  runConsole: async () => { throw new Error('浏览器预览模式无法连接数据库，请在桌面应用中执行查询'); },
  startupMode: async () => 'normal',
  uninstallInfo: async () => { throw new Error('浏览器预览模式不支持卸载'); },
  uninstall: async () => { throw new Error('浏览器预览模式不支持卸载'); },
  quitApp: async () => undefined,
};

export function demoListen(callback: () => void): () => void {
  listeners.add(callback);
  return () => { listeners.delete(callback); };
}
