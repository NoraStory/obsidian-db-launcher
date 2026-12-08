import { ArrowSquareOut, Database, MagnifyingGlass, Play, Stop, Trash } from '@phosphor-icons/react';
import { useMemo, useState } from 'react';
import { formatBytes, formatUptime } from '../lib/format';
import { DB_META } from '../types';
import type { DatabaseKind, DbInstance } from '../types';
import { Button, ConfirmDialog, DataTable, EmptyState, PageHeader, Segmented, StatusPill } from './ui';
import type { Column } from './ui';

type StatusFilter = 'all' | 'running' | 'stopped' | 'error';
type SortKey = 'name' | 'port' | 'memory';

interface Props {
  instances: DbInstance[];
  onSelect: (id: string) => void;
  onCreate: () => void;
  onStart: (id: string) => Promise<void>;
  onStop: (id: string) => Promise<void>;
  onDelete: (id: string) => Promise<void>;
  onStartAll: () => void;
  onStopAll: () => Promise<void>;
  onToast: (text: string, error?: boolean) => void;
}

const KINDS: (DatabaseKind | 'all')[] = ['all', 'mysql', 'mariadb', 'postgres', 'mongodb', 'redis', 'milvus', 'meilisearch', 'influxdb'];

export function Instances({
  instances,
  onSelect,
  onCreate,
  onStart,
  onStop,
  onDelete,
  onStartAll,
  onStopAll,
  onToast,
}: Props) {
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState<DatabaseKind | 'all'>('all');
  const [status, setStatus] = useState<StatusFilter>('all');
  const [sort, setSort] = useState<SortKey>('name');
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [deleting, setDeleting] = useState<string[] | null>(null);

  const filtered = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    const rows = instances.filter((instance) => {
      if (kind !== 'all' && instance.kind !== kind) return false;
      if (status === 'running' && instance.status !== 'running') return false;
      if (status === 'stopped' && instance.status !== 'stopped') return false;
      if (status === 'error' && instance.status !== 'error') return false;
      if (!keyword) return true;
      return `${instance.name} ${instance.port} ${DB_META[instance.kind].name} ${instance.version}`
        .toLowerCase()
        .includes(keyword);
    });
    return rows.sort((a, b) => {
      if (sort === 'port') return a.port - b.port;
      if (sort === 'memory') return b.memoryBytes - a.memoryBytes;
      return a.name.localeCompare(b.name, 'zh-CN');
    });
  }, [instances, kind, status, query, sort]);

  const allSelected = filtered.length > 0 && filtered.every((instance) => selected.has(instance.id));
  const selectedIds = [...selected].filter((id) => instances.some((instance) => instance.id === id));

  function toggle(id: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleAll() {
    setSelected((current) => {
      if (allSelected) {
        const next = new Set(current);
        filtered.forEach((instance) => next.delete(instance.id));
        return next;
      }
      const next = new Set(current);
      filtered.forEach((instance) => next.add(instance.id));
      return next;
    });
  }

  async function bulk(action: 'start' | 'stop' | 'delete') {
    const ids = selectedIds;
    if (ids.length === 0) return;
    const results = await Promise.allSettled(
      ids.map((id) => (action === 'start' ? onStart(id) : action === 'stop' ? onStop(id) : onDelete(id))),
    );
    const failed = results.filter((result) => result.status === 'rejected').length;
    const label = action === 'start' ? '启动' : action === 'stop' ? '停止' : '删除';
    onToast(
      failed === 0 ? `${ids.length} 个实例已${label}` : `${ids.length - failed} 个实例已${label}，${failed} 个失败`,
      failed > 0,
    );
    setSelected(new Set());
    setDeleting(null);
  }

  const columns: Column<DbInstance>[] = [
    {
      key: 'select',
      header: (
        <input
          type="checkbox"
          className="checkbox"
          checked={allSelected}
          onChange={toggleAll}
          aria-label="全选实例"
        />
      ),
      cell: (row) => (
        <input
          type="checkbox"
          className="checkbox"
          checked={selected.has(row.id)}
          onClick={(event) => event.stopPropagation()}
          onChange={() => toggle(row.id)}
          aria-label={`选择 ${row.name}`}
        />
      ),
    },
    {
      key: 'name',
      header: '实例',
      cell: (row) => {
        const meta = DB_META[row.kind];
        return (
          <div className="inst-name">
            <span className="db-badge" style={{ '--db-color': meta.color } as React.CSSProperties}>{meta.short}</span>
            <div>
              <strong>{row.name}</strong>
              <div className="inst-sub">{meta.name} · {row.version}</div>
            </div>
          </div>
        );
      },
    },
    {
      key: 'port',
      header: '端口',
      cell: (row) => <span className="inst-port">:{row.port}</span>,
    },
    {
      key: 'status',
      header: '状态',
      cell: (row) => <StatusPill status={row.status} />,
    },
    {
      key: 'uptime',
      header: '运行时长',
      cell: (row) => (row.status === 'running' ? formatUptime(row.uptimeSeconds) : '—'),
    },
    {
      key: 'memory',
      header: '内存',
      cell: (row) => (row.memoryBytes ? formatBytes(row.memoryBytes) : '—'),
    },
    {
      key: 'actions',
      header: '',
      align: 'right',
      cell: (row) => (
        <div className="inst-actions">
          <button
            className="icon-btn bordered"
            aria-label={row.status === 'running' ? `停止 ${row.name}` : `启动 ${row.name}`}
            onClick={(event) => {
              event.stopPropagation();
              (row.status === 'running' ? onStop(row.id) : onStart(row.id)).catch((error) =>
                onToast(String(error), true),
              );
            }}
          >
            {row.status === 'running' ? <Stop size={15} /> : <Play size={15} />}
          </button>
          <button
            className="icon-btn"
            aria-label={`打开 ${row.name} 详情`}
            onClick={(event) => {
              event.stopPropagation();
              onSelect(row.id);
            }}
          >
            <ArrowSquareOut size={15} />
          </button>
        </div>
      ),
    },
  ];

  return (
    <div className="page">
      <PageHeader
        eyebrow="实例管理"
        title="数据库实例"
        description="每个实例拥有独立目录、端口与凭据，可以单独启停，也可以批量操作。"
        actions={
          <>
            <Button variant="ghost" onClick={onStartAll} icon={<Play size={15} />}>全部启动</Button>
            <Button variant="ghost" onClick={() => onStopAll().catch((error) => onToast(String(error), true))} icon={<Stop size={15} />}>全部停止</Button>
            <Button variant="primary" onClick={onCreate} icon={<Database size={15} />}>新建实例</Button>
          </>
        }
      />

      <div className="toolbar">
        <div className="toolbar-group">
          <label className="search-input">
            <MagnifyingGlass size={15} weight="light" />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="搜索名称、端口或版本…"
              aria-label="搜索实例"
            />
          </label>
          <Segmented
            ariaLabel="按数据库类型筛选"
            value={kind}
            onChange={(value) => setKind(value)}
            options={KINDS.map((item) => ({
              value: item,
              label: item === 'all' ? '全部' : DB_META[item].name,
              count: item === 'all' ? instances.length : instances.filter((instance) => instance.kind === item).length,
            }))}
          />
        </div>
        <div className="toolbar-group">
          <select className="select" value={status} onChange={(event) => setStatus(event.target.value as StatusFilter)} aria-label="按状态筛选">
            <option value="all">全部状态</option>
            <option value="running">运行中</option>
            <option value="stopped">已停止</option>
            <option value="error">异常</option>
          </select>
          <select className="select" value={sort} onChange={(event) => setSort(event.target.value as SortKey)} aria-label="排序方式">
            <option value="name">按名称</option>
            <option value="port">按端口</option>
            <option value="memory">按内存</option>
          </select>
        </div>
      </div>

      {selectedIds.length > 0 ? (
        <div className="batch-bar">
          <span>已选择 <b>{selectedIds.length}</b> 个实例</span>
          <span className="spacer" />
          <Button size="sm" variant="ghost" onClick={() => bulk('start')} icon={<Play size={14} />}>启动</Button>
          <Button size="sm" variant="ghost" onClick={() => bulk('stop')} icon={<Stop size={14} />}>停止</Button>
          <Button size="sm" variant="danger" onClick={() => setDeleting(selectedIds)} icon={<Trash size={14} />}>删除</Button>
          <Button size="sm" variant="ghost" onClick={() => setSelected(new Set())}>取消选择</Button>
        </div>
      ) : null}

      {instances.length === 0 ? (
        <EmptyState
          icon={<Database size={20} weight="light" />}
          title="还没有数据库实例"
          description="从数据库目录下载运行时后，即可创建第一个实例。"
          action={<Button variant="primary" onClick={onCreate}>新建实例</Button>}
        />
      ) : (
        <DataTable
          columns={columns}
          rows={filtered}
          rowKey={(row) => row.id}
          template="32px minmax(190px, 2.2fr) 90px 100px 110px 90px 90px"
          onRowClick={(row) => onSelect(row.id)}
          maxHeight={560}
          empty={<p className="palette-empty">没有符合筛选条件的实例</p>}
        />
      )}

      <ConfirmDialog
        open={deleting !== null}
        danger
        title={`删除 ${deleting?.length ?? 0} 个实例？`}
        description="实例目录与其中的数据库文件将被永久删除，且无法恢复。"
        confirmLabel="永久删除"
        onCancel={() => setDeleting(null)}
        onConfirm={() => bulk('delete')}
      />
    </div>
  );
}
