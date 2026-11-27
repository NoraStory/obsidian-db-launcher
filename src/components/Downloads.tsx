import { CheckCircle, Download, Pause, Play, X } from '@phosphor-icons/react';
import type { DownloadTask } from '../types';

const statusText: Record<string, string> = { queued: '等待下载', downloading: '正在下载', paused: '已暂停', cancelled: '已取消', failed: '下载失败', verifying: '正在校验', completed: '安装完成' };

interface Props {
  tasks: DownloadTask[];
  onCancel: (id: string) => void;
  onPause: (id: string) => void;
  onResume: (id: string) => void;
}

export function Downloads({ tasks, onCancel, onPause, onResume }: Props) {
  return <div className="page downloads-page"><section className="page-title"><div><p className="eyebrow"><span />运行时管理</p><h1>下载任务</h1><p>支持暂停、断点续传与完整性校验。下载中的文件不会影响现有实例。</p></div></section>
    {tasks.length === 0 ? <div className="empty-state downloads-empty"><span className="empty-orbit"><Download size={34} weight="light" /></span><h2>当前没有下载任务</h2><p>从数据库目录选择一个版本，下载进度会显示在这里。</p></div> : <div className="download-list">{tasks.map((task) => {
      const active = task.status === 'downloading' || task.status === 'queued';
      const resumable = ['paused', 'cancelled', 'failed'].includes(task.status);
      return <article className="download-row" key={task.id}><span className="download-icon">{task.status === 'completed' ? <CheckCircle size={24} /> : <Download size={24} />}</span><div className="download-main"><div><strong>{task.name}</strong><span>{task.source} · {statusText[task.status] ?? task.status}</span></div><div className="progress-track" role="progressbar" aria-label={`${task.name}下载进度`} aria-valuemin={0} aria-valuemax={task.total} aria-valuenow={task.downloaded}><i style={{ width: `${task.total ? task.downloaded / task.total * 100 : 0}%` }} /></div><p>{(task.downloaded / 1024 / 1024).toFixed(1)} MB / {(task.total / 1024 / 1024).toFixed(1)} MB · {(task.speed / 1024 / 1024).toFixed(1)} MB/s</p>{task.error && task.status !== 'paused' && <p className="form-error">{task.error}</p>}</div><div className="download-actions">{active && <><button className="icon-button" title="暂停下载" aria-label={`暂停 ${task.name}`} onClick={() => onPause(task.id)}><Pause size={17} /></button><button className="icon-button" title="取消下载" aria-label={`取消 ${task.name}`} onClick={() => onCancel(task.id)}><X size={17} /></button></>}{resumable && <button className="button-primary small" onClick={() => onResume(task.id)}><Play size={14} />继续下载</button>}</div></article>;
    })}</div>}
  </div>;
}
