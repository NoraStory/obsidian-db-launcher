export type DatabaseKind = 'mysql' | 'postgres' | 'mongodb' | 'redis' | 'milvus' | 'meilisearch' | 'influxdb' | 'mariadb';
export type InstanceStatus = 'stopped' | 'installing' | 'starting' | 'running' | 'stopping' | 'error';
export type Page = 'overview' | 'instances' | 'catalog' | 'downloads' | 'settings';
export type InstanceTab = 'overview' | 'connection' | 'logs' | 'console' | 'settings';
export type LogSource = 'server' | 'launcher';
export type ConnectionFormat = 'uri' | 'jdbc' | 'cli' | 'env';

export interface VersionInfo {
  id: string;
  kind: DatabaseKind;
  version: string;
  channel: string;
  size: number;
  url: string;
  mirrors: string[];
  sha256: string;
  installed: boolean;
  note?: string;
}

export interface DbInstance {
  id: string;
  name: string;
  kind: DatabaseKind;
  version: string;
  runtimeId: string;
  port: number;
  username: string;
  status: InstanceStatus;
  root: string;
  pid?: number;
  createdAt: string;
  lastError?: string;
  uptimeSeconds: number;
  memoryBytes: number;
}

export interface DownloadTask {
  id: string;
  versionId: string;
  name: string;
  status: 'queued' | 'downloading' | 'paused' | 'verifying' | 'completed' | 'failed' | 'cancelled';
  downloaded: number;
  total: number;
  speed: number;
  source: string;
  error?: string;
}

export interface AppSettings {
  dataRoot: string;
  downloadSource: 'auto' | 'official' | 'mirror';
  autoStart: boolean;
  minimizeToTray: boolean;
  reducedEffects: boolean;
}

export interface CreateInstanceInput {
  versionId: string;
  name: string;
  port: number;
  username: string;
  password: string;
}

export interface BackupInfo {
  path: string;
  name: string;
  kind: DatabaseKind;
  version: string;
  runtimeId: string;
  username: string;
  exportedAt: string;
  fileCount: number;
  totalBytes: number;
}

export interface ImportInstanceInput {
  archivePath: string;
  name: string;
  port: number;
  password: string;
}

export interface LogTail {
  content: string;
  size: number;
}

export interface InstanceUsage {
  id: string;
  name: string;
  bytes: number;
}

export interface StorageUsage {
  dataRoot: string;
  total: number;
  runtimes: number;
  instances: number;
  downloads: number;
  metadata: number;
  instanceBytes: InstanceUsage[];
  runtimeCount: number;
  instanceCount: number;
  diskTotal: number;
  diskFree: number;
}

export interface QueryResult {
  columns: string[];
  rows: string[][];
  affected: number | null;
  elapsedMs: number;
  truncated: boolean;
  message: string | null;
  kind: 'table' | 'message';
}

export interface UninstallInfo {
  installDir: string;
  installBytes: number;
  dataRoot: string;
  dataBytes: number;
  dataExists: boolean;
  version: string;
}

export interface DashboardData {
  instances: DbInstance[];
  versions: VersionInfo[];
  downloads: DownloadTask[];
  settings: AppSettings;
  dataRootBytes: number;
}

export const DB_META: Record<DatabaseKind, { name: string; short: string; defaultPort: number; color: string; category: string }> = {
  mysql: { name: 'MySQL', short: 'MY', defaultPort: 3306, color: '#2f6c8c', category: '关系型' },
  postgres: { name: 'PostgreSQL', short: 'PG', defaultPort: 5432, color: '#3c6b8e', category: '关系型' },
  mariadb: { name: 'MariaDB', short: 'MA', defaultPort: 3306, color: '#4a7a8c', category: '关系型' },
  mongodb: { name: 'MongoDB', short: 'MG', defaultPort: 27017, color: '#3f7a52', category: '文档' },
  redis: { name: 'Redis', short: 'RD', defaultPort: 6379, color: '#a85a45', category: '缓存' },
  milvus: { name: 'Milvus Lite', short: 'MV', defaultPort: 19530, color: '#4668a8', category: '向量' },
  meilisearch: { name: 'Meilisearch', short: 'MS', defaultPort: 7700, color: '#b0574f', category: '搜索' },
  influxdb: { name: 'InfluxDB 3', short: 'IF', defaultPort: 8181, color: '#a06a2c', category: '时序' },
};

/** 这些数据库没有账号概念，或密码只是可选的访问密钥。 */
export const PASSWORD_OPTIONAL: DatabaseKind[] = ['milvus', 'meilisearch', 'influxdb'];
