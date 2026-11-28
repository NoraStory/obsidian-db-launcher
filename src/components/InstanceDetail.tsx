import * as Dialog from '@radix-ui/react-dialog';
import * as Tabs from '@radix-ui/react-tabs';
import { ArrowSquareOut, Check, Copy, DownloadSimple, FolderOpen, Key, Play, Stop, Trash, X } from '@phosphor-icons/react';
import { useEffect, useState } from 'react';
import { api } from '../lib/api';
import { DB_META } from '../types';
import type { DbInstance } from '../types';

interface Props { instance?: DbInstance; onClose: () => void; onStart: (id: string) => void; onStop: (id: string) => void; onDelete: (id: string) => void; onPort: (id: string, port: number) => Promise<void>; onPassword: (id: string, oldPassword: string, newPassword: string) => Promise<void>; onExport: (id: string) => Promise<boolean>; }

export function InstanceDetail({ instance, onClose, onStart, onStop, onDelete, onPort, onPassword, onExport }: Props) {
  const [logs, setLogs] = useState('正在读取日志…');
  const [copied, setCopied] = useState(false);
  const [port, setPort] = useState(0);
  const [oldPassword, setOldPassword] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [message, setMessage] = useState('');
  const [exporting, setExporting] = useState(false);
  useEffect(() => { if (instance) { setPort(instance.port); setMessage(''); api.logs(instance.id).then(setLogs).catch((e) => setLogs(String(e))); } }, [instance?.id, instance?.status]);
  if (!instance) return null;
  const meta = DB_META[instance.kind];
  const connection = `${instance.kind === 'postgres' ? 'postgresql' : instance.kind}://${instance.username}:••••••••@127.0.0.1:${instance.port}`;
  return <Dialog.Root open onOpenChange={(open) => !open && onClose()}><Dialog.Portal><Dialog.Overlay className="dialog-overlay" /><Dialog.Content className="detail-dialog" aria-describedby={undefined}>
    <div className="detail-head"><div className={`db-logo ${instance.kind}`} style={{ '--db-color': meta.color } as React.CSSProperties}><span>{meta.short}</span></div><div><Dialog.Title>{instance.name}</Dialog.Title><p>{meta.name} {instance.version}<span className={`status ${instance.status}`}><i />{instance.status === 'running' ? '运行中' : '已停止'}</span></p></div><Dialog.Close className="icon-button"><X size={19} /></Dialog.Close></div>
    <Tabs.Root defaultValue="overview" className="detail-tabs"><Tabs.List><Tabs.Trigger value="overview">概览</Tabs.Trigger><Tabs.Trigger value="logs">运行日志</Tabs.Trigger><Tabs.Trigger value="config">实例设置</Tabs.Trigger></Tabs.List>
      <Tabs.Content value="overview" className="detail-body"><section className="connection-panel"><span>连接地址</span><div><code>{connection}</code><button onClick={() => { navigator.clipboard.writeText(connection); setCopied(true); setTimeout(() => setCopied(false), 1600); }}>{copied ? <Check size={16} /> : <Copy size={16} />}</button></div><p>密码已脱敏 · 仅监听本地回环地址</p></section><div className="detail-stats"><div><span>进程 PID</span><strong>{instance.pid ?? '—'}</strong></div><div><span>内存占用</span><strong>{instance.memoryBytes ? `${Math.round(instance.memoryBytes / 1024 / 1024)} MB` : '—'}</strong></div><div><span>管理员</span><strong>{instance.username}</strong></div></div><section className="path-panel"><FolderOpen size={20} weight="light" /><div><span>实例目录</span><code>{instance.root}</code></div><ArrowSquareOut size={16} /></section><div className="detail-actions"><button className="button-primary" onClick={() => instance.status === 'running' ? onStop(instance.id) : onStart(instance.id)}>{instance.status === 'running' ? <Stop size={16} /> : <Play size={16} />}{instance.status === 'running' ? '停止实例' : '启动实例'}</button><button className="button-danger" onClick={() => { if (confirm(`确定删除“${instance.name}”？实例数据将被永久删除。`)) { onDelete(instance.id); onClose(); } }}><Trash size={16} />删除实例</button><button className="button-secondary" disabled={instance.status !== 'stopped' || exporting} title={instance.status !== 'stopped' ? '正常停止实例后才能生成一致性备份' : '导出数据文件与校验清单'} onClick={async () => { setExporting(true); try { await onExport(instance.id); } finally { setExporting(false); } }}><DownloadSimple size={16} />{exporting ? '正在导出…' : '导出备份'}</button></div><p className="backup-hint">{instance.status === 'stopped' ? '备份包含数据与 SHA-256 清单，不包含密码和日志。' : '导出前请正常停止实例，确保数据文件完整一致。'}</p></Tabs.Content>
      <Tabs.Content value="logs" className="detail-body"><div className="log-toolbar"><span>实例输出 · 自动脱敏</span><div><button onClick={() => api.logs(instance.id).then(setLogs)}>刷新日志</button><button onClick={() => api.exportDiagnostics(instance.id)}>导出诊断包</button></div></div><pre className="log-view">{logs}</pre></Tabs.Content>
      <Tabs.Content value="config" className="detail-body config-body"><section><h3>网络配置</h3><p>修改端口会重启实例，失败时自动恢复原配置。</p><div className="inline-setting"><label>固定端口<input type="number" value={port} min="1024" max="65535" onChange={(e) => setPort(Number(e.target.value))} /></label><button className="button-primary small" disabled={port === instance.port} onClick={async () => { try { await onPort(instance.id, port); setMessage('端口已更新'); } catch (e) { setMessage(String(e)); } }}>应用端口</button></div></section><section><h3><Key size={17} />修改管理员密码</h3><p>通过数据库客户端安全修改，密码不会出现在进程参数中。</p><div className="password-form"><input type="password" placeholder="当前密码" value={oldPassword} onChange={(e) => setOldPassword(e.target.value)} autoComplete="current-password" /><input type="password" placeholder="新密码（至少 8 位）" value={newPassword} onChange={(e) => setNewPassword(e.target.value)} autoComplete="new-password" /><button className="button-primary small" disabled={newPassword.length < 8} onClick={async () => { try { await onPassword(instance.id, oldPassword, newPassword); setOldPassword(''); setNewPassword(''); setMessage('密码已更新'); } catch (e) { setMessage(String(e)); } }}>更新密码</button></div></section>{message && <p className="setting-message">{message}</p>}</Tabs.Content>
    </Tabs.Root>
  </Dialog.Content></Dialog.Portal></Dialog.Root>;
}
