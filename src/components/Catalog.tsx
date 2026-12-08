import { Check, DownloadSimple, MagnifyingGlass, Plus, Trash } from '@phosphor-icons/react';
import { useMemo, useState } from 'react';
import { DB_META } from '../types';
import type { DatabaseKind, VersionInfo } from '../types';
import { Button, ConfirmDialog, EmptyState, PageHeader, Segmented } from './ui';

interface Props {
  versions: VersionInfo[];
  onInstall: (id: string) => void;
  onCreate: (id?: string) => void;
  onUninstall: (id: string) => void;
}

export function Catalog({ versions, onInstall, onCreate, onUninstall }: Props) {
  const [kind, setKind] = useState<DatabaseKind | 'all'>('all');
  const [query, setQuery] = useState('');
  const [uninstalling, setUninstalling] = useState<VersionInfo | null>(null);

  const filtered = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    return versions.filter(
      (version) =>
        (kind === 'all' || version.kind === kind) &&
        `${version.version} ${DB_META[version.kind].name}`.toLowerCase().includes(keyword),
    );
  }, [versions, kind, query]);

  return (
    <div className="page">
      <PageHeader
        eyebrow="官方发行版"
        title="数据库目录"
        description="按需下载经过 SHA-256 校验的 Windows 原生运行时，可被多个隔离实例复用。每类数据库当前提供一个维护中的版本。"
      />

      <div className="toolbar">
        <div className="toolbar-group">
          <Segmented
            ariaLabel="按数据库类型筛选"
            value={kind}
            onChange={setKind}
            options={(['all', 'mysql', 'mariadb', 'postgres', 'mongodb', 'redis', 'milvus', 'meilisearch', 'influxdb'] as const).map((item) => ({
              value: item,
              label: item === 'all' ? '全部' : DB_META[item].name,
              count: item === 'all' ? versions.length : versions.filter((version) => version.kind === item).length,
            }))}
          />
        </div>
        <label className="search-input">
          <MagnifyingGlass size={15} weight="light" />
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="搜索版本…"
            aria-label="搜索数据库版本"
          />
        </label>
      </div>

      {filtered.length === 0 ? (
        <EmptyState
          icon={<MagnifyingGlass size={20} weight="light" />}
          title="没有找到匹配的版本"
          description="尝试更换数据库类型或搜索关键词。"
        />
      ) : (
        <div className="catalog-grid">
          {filtered.map((item) => {
            const meta = DB_META[item.kind];
            return (
              <article className="version-card" key={item.id}>
                <div className="version-head">
                  <span className="db-badge" style={{ '--db-color': meta.color } as React.CSSProperties}>{meta.short}</span>
                  <span className="channel">{item.channel}</span>
                </div>
                <div className="version-name">{meta.name}</div>
                <div className="version-number">{item.version}</div>
                <p className="version-note">
                  {item.note ?? '官方 Windows x64 便携运行时，可被多个隔离实例复用。'}
                </p>
                <div className="version-meta">
                  <span>架构<b>Windows x64</b></span>
                  <span>安装包<b>{item.size ? `${(item.size / 1024 / 1024).toFixed(0)} MB` : '官方源'}</b></span>
                </div>
                <div className="version-actions">
                  {item.installed ? (
                    <>
                      <span className="installed"><Check size={14} />已就绪</span>
                      <div>
                        <Button size="sm" variant="ghost" aria-label={`卸载 ${meta.name} 运行时`} onClick={() => setUninstalling(item)} icon={<Trash size={14} />} />
                        <Button size="sm" variant="primary" onClick={() => onCreate(item.id)} icon={<Plus size={14} />}>创建实例</Button>
                      </div>
                    </>
                  ) : (
                    <Button size="sm" variant="primary" block onClick={() => onInstall(item.id)} icon={<DownloadSimple size={15} />}>
                      {item.kind === 'redis' ? '下载并配置' : '下载运行时'}
                    </Button>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      )}

      <ConfirmDialog
        open={uninstalling !== null}
        title={`卸载 ${uninstalling ? DB_META[uninstalling.kind].name : ''} ${uninstalling?.version ?? ''} 运行时？`}
        description="仅当没有实例引用该运行时才能卸载，实例数据不会被删除。"
        confirmLabel="卸载运行时"
        danger
        onCancel={() => setUninstalling(null)}
        onConfirm={() => {
          if (uninstalling) onUninstall(uninstalling.id);
          setUninstalling(null);
        }}
      />
    </div>
  );
}
