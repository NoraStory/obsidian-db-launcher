import { Copy, DownloadSimple, FolderOpen, Play, Stop, Trash } from '@phosphor-icons/react';
import { useEffect, useState } from 'react';
import { api } from '../../lib/api';
import { copyText, formatBytes, formatUptime } from '../../lib/format';
import type { DbInstance } from '../../types';
import { Button, ConfirmDialog } from '../ui';

interface Props {
  instance: DbInstance;
  onStart: (id: string) => void;
  onStop: (id: string) => void;
  onDelete: (id: string) => void;
  onExport: (id: string) => Promise<boolean>;
  onOpenConnection: () => void;
  onOpenLogs: () => void;
}

export function OverviewTab({ instance, onStart, onStop, onDelete, onExport, onOpenConnection, onOpenLogs }: Props) {
  const [storage, setStorage] = useState<number>();
  const [copied, setCopied] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  useEffect(() => {
    let disposed = false;
    api
      .storageUsage()
      .then((usage) => {
        if (disposed) return;
        setStorage(usage.instanceBytes.find((item) => item.id === instance.id)?.bytes);
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
    };
  }, [instance.id]);

  const running = instance.status === 'running';

  return (
    <div>
      <div className="detail-stats">
        <div>
          <span>进程 PID</span>
          <strong>{instance.pid ?? '—'}</strong>
        </div>
        <div>
          <span>内存占用</span>
          <strong>{instance.memoryBytes ? formatBytes(instance.memoryBytes) : '—'}</strong>
        </div>
        <div>
          <span>运行时长</span>
          <strong>{running ? formatUptime(instance.uptimeSeconds) : '未运行'}</strong>
        </div>
        <div>
          <span>数据占用</span>
          <strong>{storage !== undefined ? formatBytes(storage) : '统计中…'}</strong>
        </div>
      </div>

      {instance.lastError ? (
        <div className="detail-section">
          <h3>最近提示</h3>
          <p className="error-text">{instance.lastError}</p>
        </div>
      ) : null}

      <div className="detail-section">
        <h3><FolderOpen size={15} weight="light" />实例目录</h3>
        <div className="copy-row">
          <code title={instance.root}>{instance.root}</code>
          <Button
            size="sm"
            variant="ghost"
            icon={<Copy size={14} />}
            onClick={async () => {
              if (await copyText(instance.root)) {
                setCopied(true);
                setTimeout(() => setCopied(false), 1500);
              }
            }}
          >
            {copied ? '已复制' : '复制'}
          </Button>
        </div>
      </div>

      <div className="detail-section">
        <h3>运行时</h3>
        <p className="mono muted">{instance.runtimeId}</p>
      </div>

      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginTop: 18 }}>
        <Button
          variant="primary"
          icon={running ? <Stop size={15} /> : <Play size={15} />}
          onClick={() => (running ? onStop(instance.id) : onStart(instance.id))}
        >
          {running ? '停止实例' : '启动实例'}
        </Button>
        <Button variant="secondary" onClick={onOpenConnection}>查看连接信息</Button>
        <Button variant="secondary" onClick={onOpenLogs}>运行日志</Button>
        <span style={{ flex: 1 }} />
        <Button
          variant="secondary"
          icon={<DownloadSimple size={15} />}
          loading={exporting}
          disabled={instance.status !== 'stopped'}
          title={instance.status !== 'stopped' ? '正常停止实例后才能生成一致性备份' : '导出数据文件与校验清单'}
          onClick={async () => {
            setExporting(true);
            try {
              await onExport(instance.id);
            } finally {
              setExporting(false);
            }
          }}
        >
          导出备份
        </Button>
        <Button variant="danger" icon={<Trash size={15} />} onClick={() => setConfirmDelete(true)}>
          删除实例
        </Button>
      </div>

      <p className="muted" style={{ fontSize: 11.5, marginTop: 12 }}>
        {instance.status === 'stopped'
          ? '备份包含数据与 SHA-256 清单，不包含密码和日志。'
          : '导出前请正常停止实例，确保数据文件完整一致。'}
      </p>

      <ConfirmDialog
        open={confirmDelete}
        danger
        title={`删除「${instance.name}」？`}
        description="实例目录与其中的数据库文件将被永久删除，且无法恢复。"
        confirmLabel="永久删除"
        onCancel={() => setConfirmDelete(false)}
        onConfirm={() => {
          setConfirmDelete(false);
          onDelete(instance.id);
        }}
      />
    </div>
  );
}
