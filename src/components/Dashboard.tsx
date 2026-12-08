import {
  ArrowUpRight,
  Cpu,
  Database,
  FolderOpen,
  HardDrives,
  Play,
  Plus,
  Stop,
} from '@phosphor-icons/react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { api } from '../lib/api';
import { formatBytes, formatUptime, percent } from '../lib/format';
import { useCountUp } from '../lib/useCountUp';
import { DB_META } from '../types';
import type { DbInstance, StorageUsage } from '../types';
import { Button, EmptyState, PageHeader, StatusPill } from './ui';

interface Props {
  instances: DbInstance[];
  dataRoot: string;
  dataRootBytes: number;
  onCreate: () => void;
  onStop: (id: string) => void;
  onSelect: (id: string) => void;
  onCatalog: () => void;
  onOpenInstances: () => void;
}

export function Dashboard({
  instances,
  dataRoot,
  dataRootBytes,
  onCreate,
  onStop,
  onSelect,
  onCatalog,
  onOpenInstances,
}: Props) {
  const [storage, setStorage] = useState<StorageUsage>();
  const running = instances.filter((item) => item.status === 'running');
  const memory = instances.reduce((sum, item) => sum + item.memoryBytes, 0);
  const memoryPeak = Math.max(1, ...instances.map((item) => item.memoryBytes));

  const loadStorage = useCallback(async (force = false) => {
    try {
      setStorage(await api.storageUsage(force));
    } catch {
      // 存储统计失败不影响主流程
    }
  }, []);

  useEffect(() => {
    loadStorage();
  }, [loadStorage, instances.length, running.length]);

  const diskUsed = storage ? Math.max(0, storage.diskTotal - storage.diskFree) : 0;
  const diskPercent = percent(diskUsed, storage?.diskTotal ?? 0);
  const totalBytes = storage?.total ?? dataRootBytes;

  const instanceCount = Math.round(useCountUp(instances.length));
  const runningCount = Math.round(useCountUp(running.length));
  const memoryValue = Math.round(useCountUp(memory / 1024 / 1024));
  const storageValue = Math.round(useCountUp(totalBytes));

  const runningList = useMemo(() => running.slice(0, 4), [running]);

  return (
    <div className="page">
      <PageHeader
        eyebrow="本地环境概览"
        title="工作台"
        description="轻量、隔离、随需启停。所有数据库都运行在本机，不注册系统服务。"
        actions={
          <>
            <Button variant="ghost" onClick={onCatalog} icon={<ArrowUpRight size={15} />}>
              浏览数据库目录
            </Button>
            <Button variant="primary" onClick={onCreate} icon={<Plus size={15} />}>
              新建实例
            </Button>
          </>
        }
      />

      <section className="metrics">
        <article className="metric">
          <span className="metric-label"><Database size={14} weight="light" />数据库实例</span>
          <strong className="metric-value">{instanceCount}<small>个</small></strong>
          <span className="metric-foot"><b>{runningCount}</b> 个正在运行</span>
        </article>
        <article className="metric">
          <span className="metric-label"><Cpu size={14} weight="light" />活跃进程</span>
          <strong className="metric-value">{runningCount}<small>个</small></strong>
          <span className="metric-foot">监听于 127.0.0.1</span>
        </article>
        <article className="metric">
          <span className="metric-label"><HardDrives size={14} weight="light" />内存占用</span>
          <strong className="metric-value">{memoryValue}<small>MB</small></strong>
          <span className="metric-foot">所有运行实例合计</span>
          {instances.length > 0 ? (
            <div className="spark" aria-hidden="true">
              {instances.slice(0, 12).map((item) => (
                <i key={item.id} style={{ height: `${Math.max(6, (item.memoryBytes / memoryPeak) * 100)}%` }} />
              ))}
            </div>
          ) : null}
        </article>
        <article className="metric">
          <span className="metric-label"><FolderOpen size={14} weight="light" />数据目录占用</span>
          <strong className="metric-value">{formatBytes(storageValue).replace(' ', '')}</strong>
          <span className="metric-foot">
            {storage ? `所在磁盘剩余 ${formatBytes(storage.diskFree)}` : '正在统计数据目录'}
          </span>
        </article>
      </section>

      <div className="dash-split">
        <section>
          <div className="dash-heading">
            <div>
              <h2>运行中的实例</h2>
              <span>{instances.length} 个本地实例</span>
            </div>
            <Button variant="ghost" size="sm" onClick={onOpenInstances}>
              管理全部实例
            </Button>
          </div>

          {instances.length === 0 ? (
            <EmptyState
              icon={<Database size={20} weight="light" />}
              title="还没有数据库实例"
              description="先在数据库目录下载一个运行时，再创建你的第一个隔离实例。"
              action={
                <div style={{ display: 'flex', gap: 8, justifyContent: 'center' }}>
                  <Button variant="secondary" onClick={onCatalog}>下载运行时</Button>
                  <Button variant="primary" onClick={onCreate}>创建实例</Button>
                </div>
              }
            />
          ) : runningList.length === 0 ? (
            <EmptyState
              icon={<Play size={20} weight="light" />}
              title="当前没有运行中的实例"
              description="从下方实例列表或数据库实例页启动一个数据库。"
              action={<Button variant="secondary" onClick={onOpenInstances}>查看全部实例</Button>}
            />
          ) : (
            <div className="dash-list">
              {runningList.map((item) => {
                const meta = DB_META[item.kind];
                return (
                  <article
                    key={item.id}
                    className="run-card"
                    role="button"
                    tabIndex={0}
                    onClick={() => onSelect(item.id)}
                    onKeyDown={(event) => event.key === 'Enter' && onSelect(item.id)}
                  >
                    <span className="db-badge" style={{ '--db-color': meta.color } as React.CSSProperties}>
                      {meta.short}
                    </span>
                    <div className="run-main">
                      <div className="run-title">
                        <h3>{item.name}</h3>
                        <StatusPill status={item.status} />
                      </div>
                      <div className="run-meta">
                        <span>{meta.name}</span>
                        <b>{item.version}</b>
                        <span>·</span>
                        <b>127.0.0.1:{item.port}</b>
                      </div>
                    </div>
                    <div className="run-usage">
                      {Math.round(item.memoryBytes / 1024 / 1024)} MB
                      <br />
                      {formatUptime(item.uptimeSeconds)}
                    </div>
                    <Button
                      variant="ghost"
                      size="sm"
                      aria-label={`停止 ${item.name}`}
                      icon={<Stop size={15} />}
                      onClick={(event) => {
                        event.stopPropagation();
                        onStop(item.id);
                      }}
                    />
                  </article>
                );
              })}
            </div>
          )}
        </section>

        <aside className="panel storage-panel">
          <div className="dash-heading">
            <h2>本地存储</h2>
            <span>{storageLoadingLabel(storage)}</span>
          </div>
          <div className="storage-top">
            <div className="ring" style={{ '--pct': `${diskPercent}%` } as React.CSSProperties}>
              <div>
                {storage ? (
                  <>
                    <strong>{formatBytes(diskUsed).replace(' ', '')}</strong>
                    <span>磁盘已用 · {diskPercent.toFixed(0)}%</span>
                  </>
                ) : (
                  <>
                    <span className="skeleton skeleton-line" style={{ width: 54, height: 16, margin: '0 auto' }} />
                    <span className="skeleton skeleton-line" style={{ width: 72, height: 9, margin: '6px auto 0' }} />
                  </>
                )}
              </div>
            </div>
          </div>
          <div className="breakdown">
            {storage ? (
              <>
                <div className="breakdown-row"><span>运行时（{storage.runtimeCount}）</span><b>{formatBytes(storage.runtimes)}</b></div>
                <div className="breakdown-row"><span>实例数据（{storage.instanceCount}）</span><b>{formatBytes(storage.instances)}</b></div>
                <div className="breakdown-row"><span>下载缓存</span><b>{formatBytes(storage.downloads)}</b></div>
                <div className="breakdown-row"><span>元数据</span><b>{formatBytes(storage.metadata)}</b></div>
              </>
            ) : (
              [0, 1, 2, 3].map((row) => (
                <div className="breakdown-row" key={row}>
                  <span className="skeleton skeleton-line" style={{ width: 100 }} />
                  <span className="skeleton skeleton-line" style={{ width: 52 }} />
                </div>
              ))
            )}
          </div>
          <div className="storage-path" title={dataRoot}>{dataRoot}</div>
          <div className="storage-actions">
            <span>运行时与实例合计 {formatBytes(storage?.total ?? totalBytes)}</span>
            <Button variant="ghost" size="sm" onClick={() => loadStorage(true)}>刷新</Button>
          </div>
        </aside>
      </div>
    </div>
  );
}

function storageLoadingLabel(storage?: StorageUsage) {
  if (!storage) return '统计中…';
  return `${storage.runtimeCount} 个运行时 · ${storage.instanceCount} 个实例`;
}
