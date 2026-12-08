import { CheckCircle, FileArchive, FolderOpen, UploadSimple, WarningCircle, X } from '@phosphor-icons/react';
import { useEffect, useState } from 'react';
import { api } from '../lib/api';
import { DB_META } from '../types';
import type { BackupInfo, DbInstance, ImportInstanceInput, VersionInfo } from '../types';
import { Button, Dialog, DialogClose, DialogTitle, Field } from './ui';

interface Props {
  open: boolean;
  onOpen: (open: boolean) => void;
  versions: VersionInfo[];
  instances: DbInstance[];
  onImport: (input: ImportInstanceInput) => Promise<void>;
}

function restoredName(source: string, instances: DbInstance[]) {
  const base = `${source} · 恢复`;
  if (!instances.some((item) => item.name === base)) return base;
  let index = 2;
  while (instances.some((item) => item.name === `${base} ${index}`)) index += 1;
  return `${base} ${index}`;
}

function availablePort(kind: BackupInfo['kind'], instances: DbInstance[]) {
  let port = DB_META[kind].defaultPort;
  while (instances.some((item) => item.port === port)) port += 1;
  return port;
}

export function ImportDialog({ open, onOpen, versions, instances, onImport }: Props) {
  const [info, setInfo] = useState<BackupInfo>();
  const [name, setName] = useState('');
  const [port, setPort] = useState(0);
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    if (!open) return;
    setInfo(undefined);
    setName('');
    setPort(0);
    setPassword('');
    setBusy(false);
    setError('');
  }, [open]);

  const runtimeReady = info ? versions.some((item) => item.id === info.runtimeId && item.installed) : false;

  async function choose() {
    setError('');
    try {
      const selected = await api.chooseBackup();
      if (!selected) return;
      setInfo(selected);
      setName(restoredName(selected.name, instances));
      setPort(availablePort(selected.kind, instances));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function submit(event: React.FormEvent) {
    event.preventDefault();
    if (!info || !runtimeReady || password.length < 8 || busy) return;
    setBusy(true);
    setError('');
    try {
      await onImport({ archivePath: info.path, name: name.trim(), port, password });
      onOpen(false);
    } catch (reason) {
      setError(String(reason));
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => !busy && onOpen(next)}>
      <div className="dialog-head">
        <div>
          <p className="eyebrow">备份恢复</p>
          <DialogTitle asChild>
            <h2>从备份恢复</h2>
          </DialogTitle>
          <p>恢复为一个新实例，不覆盖现有数据。</p>
        </div>
        <DialogClose asChild>
          <button className="icon-btn" aria-label="关闭" disabled={busy}><X size={18} /></button>
        </DialogClose>
      </div>

      <form onSubmit={submit} style={{ display: 'flex', flexDirection: 'column', minHeight: 0 }}>
        <div className="dialog-body">
          <div className="form-stack">
            <button type="button" className="backup-picker" onClick={choose} disabled={busy}>
              {info ? <FileArchive size={24} weight="light" /> : <FolderOpen size={24} weight="light" />}
              <span>
                <strong>{info ? info.path.split(/[\\/]/).pop() : '选择 Obsidian DB 备份包'}</strong>
                <small>{info ? info.path : '仅支持由本应用导出的 .zip 文件'}</small>
              </span>
              <span>浏览</span>
            </button>

            {info ? (
              <>
                <div className="backup-summary">
                  <div><span>数据库</span><strong>{DB_META[info.kind].name} {info.version}</strong></div>
                  <div><span>原实例</span><strong>{info.name}</strong></div>
                  <div><span>数据文件</span><strong>{info.fileCount.toLocaleString()} 个 · {(info.totalBytes / 1024 / 1024).toFixed(1)} MB</strong></div>
                  <div><span>导出时间</span><strong>{new Date(info.exportedAt).toLocaleString('zh-CN')}</strong></div>
                  <p className={runtimeReady ? 'ready' : ''}>
                    {runtimeReady ? <CheckCircle size={14} /> : <WarningCircle size={14} />}
                    {runtimeReady ? '对应运行时已安装，可以恢复' : '请先到数据库目录安装相同版本的运行时'}
                  </p>
                </div>
                <div className="form-grid">
                  <Field label="新实例名称">
                    <input className="input" value={name} maxLength={64} required onChange={(event) => setName(event.target.value)} />
                  </Field>
                  <Field label="本地端口">
                    <input
                      className="input"
                      type="number"
                      min={1024}
                      max={65535}
                      value={port || ''}
                      required
                      onChange={(event) => setPort(Number(event.target.value))}
                    />
                  </Field>
                </div>
                <Field label="原实例管理员密码" hint="用于连接恢复后的数据库，仅保存到本机凭据保管库">
                  <input
                    className="input"
                    type="password"
                    value={password}
                    autoComplete="current-password"
                    required
                    onChange={(event) => setPassword(event.target.value)}
                  />
                </Field>
                <p className="form-note">备份包不包含密码。恢复后请先启动实例，验证数据与连接是否正常。</p>
              </>
            ) : null}

            {error ? <p className="error-text" role="alert">{error}</p> : null}
          </div>
        </div>

        <div className="dialog-foot">
          <span className="muted" style={{ fontSize: 11 }}>逐项校验 SHA-256 · 原备份保持不变</span>
          <Button
            type="submit"
            variant="primary"
            loading={busy}
            disabled={!info || !runtimeReady || !name.trim() || password.length < 8}
            icon={<UploadSimple size={15} />}
          >
            {busy ? '正在校验与恢复' : '恢复为新实例'}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
