import { CheckCircle, DownloadSimple, Pause, Play, X } from '@phosphor-icons/react';
import { useMemo, useState } from 'react';
import { formatBytes } from '../lib/format';
import type { DownloadTask } from '../types';
import { Button, EmptyState, PageHeader } from './ui';

const statusText: Record<DownloadTask['status'], string> = {
  queued: '等待下载',
  downloading: '正在下载',
  paused: '已暂停',
  cancelled: '已取消',
  failed: '下载失败',
  verifying: '正在校验',
  completed: '安装完成',
};

interface Props {
  tasks: DownloadTask[];
  onCancel: (id: string) => void;
  onPause: (id: string) => void;
  onResume: (id: string) => void;
}

export function Downloads({ tasks, onCancel, onPause, onResume }: Props) {
  const [hidden, setHidden] = useState<string[]>([]);
  const visible = useMemo(() => tasks.filter((task) => !hidden.includes(task.id)), [tasks, hidden]);
  const completed = visible.filter((task) => task.status === 'completed');

  return (
    <div className="page">
      <PageHeader
        eyebrow="运行时管理"
        title="下载任务"
        description="支持暂停、断点续传与 SHA-256 完整性校验。下载过程不会影响已有实例。"
        actions={
          completed.length > 0 ? (
            <Button variant="ghost" onClick={() => setHidden((current) => [...current, ...completed.map((task) => task.id)])}>
              清除已完成（{completed.length}）
            </Button>
          ) : undefined
        }
      />

      {visible.length === 0 ? (
        <EmptyState
          icon={<DownloadSimple size={20} weight="light" />}
          title="当前没有下载任务"
          description="从数据库目录选择一个版本，下载进度会显示在这里。"
        />
      ) : (
        <div className="download-list">
          {visible.map((task) => {
            const percentValue = task.total ? Math.min(100, (task.downloaded / task.total) * 100) : 0;
            const active = task.status === 'downloading' || task.status === 'queued';
            const resumable = task.status === 'paused' || task.status === 'cancelled' || task.status === 'failed';
            return (
              <article className="download-row" key={task.id}>
                <span className={`download-icon ${task.status === 'completed' ? 'done' : ''}`}>
                  {task.status === 'completed' ? <CheckCircle size={20} /> : <DownloadSimple size={20} />}
                </span>
                <div className="download-main">
                  <div className="download-top">
                    <strong>{task.name}</strong>
                    <span>{task.source} · {statusText[task.status] ?? task.status}</span>
                  </div>
                  <div
                    className="progress"
                    role="progressbar"
                    aria-label={`${task.name} 下载进度`}
                    aria-valuemin={0}
                    aria-valuemax={task.total}
                    aria-valuenow={task.downloaded}
                  >
                    <i style={{ width: `${percentValue}%` }} />
                  </div>
                  <span className="download-foot">
                    {formatBytes(task.downloaded)} / {formatBytes(task.total)} · {(task.speed / 1024 / 1024).toFixed(1)} MB/s
                  </span>
                  {task.error && task.status !== 'paused' ? <span className="error-text">{task.error}</span> : null}
                </div>
                <div className="download-actions">
                  {active ? (
                    <>
                      <button className="icon-btn" title="暂停下载" aria-label={`暂停 ${task.name}`} onClick={() => onPause(task.id)}>
                        <Pause size={16} />
                      </button>
                      <button className="icon-btn" title="取消下载" aria-label={`取消 ${task.name}`} onClick={() => onCancel(task.id)}>
                        <X size={16} />
                      </button>
                    </>
                  ) : null}
                  {resumable ? (
                    <Button size="sm" variant="primary" onClick={() => onResume(task.id)} icon={<Play size={13} />}>
                      {task.status === 'failed' ? '重试下载' : '继续下载'}
                    </Button>
                  ) : null}
                </div>
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
}
