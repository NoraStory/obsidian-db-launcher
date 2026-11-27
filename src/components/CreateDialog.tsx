import * as Dialog from '@radix-ui/react-dialog';
import { ArrowLeft, ArrowRight, Check, Database, X } from '@phosphor-icons/react';
import { useEffect, useMemo, useState } from 'react';
import { DB_META } from '../types';
import type { CreateInstanceInput, DbInstance, VersionInfo } from '../types';

interface Props { open: boolean; versions: VersionInfo[]; instances: DbInstance[]; initialVersion?: string; onOpen: (open: boolean) => void; onCreate: (input: CreateInstanceInput) => Promise<void>; }

export function CreateDialog({ open, versions, instances, initialVersion, onOpen, onCreate }: Props) {
  const installed = versions.filter((v) => v.installed);
  const [step, setStep] = useState(1);
  const [versionId, setVersionId] = useState(initialVersion ?? installed[0]?.id ?? '');
  const [name, setName] = useState('我的开发数据库');
  const [port, setPort] = useState(3306);
  const [username, setUsername] = useState('root');
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const selected = versions.find((v) => v.id === versionId);
  const nextPort = useMemo(() => { if (!selected) return 3306; let candidate = DB_META[selected.kind].defaultPort; const used = new Set(instances.map((i) => i.port)); while (used.has(candidate)) candidate++; return candidate; }, [selected, instances]);
  useEffect(() => { if (open) { const id = initialVersion && installed.some((v) => v.id === initialVersion) ? initialVersion : installed[0]?.id ?? ''; setVersionId(id); setStep(1); setError(''); setPassword(''); } }, [open, initialVersion]);
  useEffect(() => { if (selected) { setPort(nextPort); setUsername(selected.kind === 'postgres' ? 'postgres' : selected.kind === 'redis' ? 'default' : 'root'); setName(`${DB_META[selected.kind].name} 开发库`); } }, [versionId]);
  async function submit() { if (!selected || password.length < 8) { setError('密码至少需要 8 个字符'); return; } setBusy(true); setError(''); try { await onCreate({ versionId, name: name.trim(), port, username: username.trim(), password }); onOpen(false); } catch (e) { setError(String(e)); } finally { setBusy(false); } }
  return <Dialog.Root open={open} onOpenChange={onOpen}><Dialog.Portal><Dialog.Overlay className="dialog-overlay" /><Dialog.Content className="create-dialog" aria-describedby="create-description">
    <div className="dialog-head"><div><span className="dialog-step">NEW INSTANCE · 0{step}</span><Dialog.Title>创建数据库实例</Dialog.Title><Dialog.Description id="create-description">独立配置，互不干扰。只需两步即可准备本地开发环境。</Dialog.Description></div><Dialog.Close className="icon-button"><X size={19} /></Dialog.Close></div>
    <div className="step-track"><span className={step >= 1 ? 'active' : ''}><i>{step > 1 ? <Check size={12} /> : '1'}</i>选择运行时</span><b /><span className={step >= 2 ? 'active' : ''}><i>2</i>配置实例</span></div>
    {step === 1 ? <div className="runtime-options">{installed.map((item) => <button key={item.id} className={versionId === item.id ? 'selected' : ''} onClick={() => setVersionId(item.id)}><div className={`db-logo ${item.kind}`} style={{ '--db-color': DB_META[item.kind].color } as React.CSSProperties}><span>{DB_META[item.kind].short}</span></div><span><strong>{DB_META[item.kind].name}</strong><small>{item.version} · {item.channel}</small></span><i className="radio-dot">{versionId === item.id && <Check size={12} />}</i></button>)}{installed.length === 0 && <div className="empty-inline"><Database size={28} /><p>请先在数据库目录下载一个运行时。</p></div>}</div> : <div className="instance-form"><label>实例名称<input value={name} onChange={(e) => setName(e.target.value)} maxLength={40} autoFocus /></label><div className="form-row"><label>监听地址<input value="127.0.0.1" disabled /><small>仅限本机访问</small></label><label>端口号<input type="number" min="1024" max="65535" value={port} onChange={(e) => setPort(Number(e.target.value))} /><small>{instances.some((i) => i.port === port) ? '端口已被实例预留' : '端口当前可用'}</small></label></div><div className="form-row"><label>管理员账号<input value={username} disabled={selected?.kind === 'mysql' || selected?.kind === 'redis'} onChange={(e) => setUsername(e.target.value)} /></label><label>管理员密码<input type="password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="至少 8 个字符" autoComplete="new-password" /></label></div><div className="form-note"><span>密码保存在 Windows 凭据保管库，不写入 SQLite 或启动器日志。</span></div></div>}
    {error && <p className="form-error">{error}</p>}
    <div className="dialog-footer"><div>{selected && step === 2 && <span className="config-summary"><b>{DB_META[selected.kind].name} {selected.version}</b> · 127.0.0.1:{port}</span>}</div><div>{step === 2 && <button className="button-ghost" onClick={() => setStep(1)}><ArrowLeft size={15} />上一步</button>}{step === 1 ? <button className="button-primary" disabled={!selected} onClick={() => setStep(2)}>继续配置<ArrowRight size={16} /></button> : <button className="button-primary" disabled={busy || !name.trim() || instances.some((i) => i.port === port)} onClick={submit}>{busy ? <span className="spinner" /> : <Check size={16} />}创建实例</button>}</div></div>
  </Dialog.Content></Dialog.Portal></Dialog.Root>;
}
