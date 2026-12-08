import { ArrowLeft, ArrowRight, Check, Database, X } from '@phosphor-icons/react';
import { useEffect, useMemo, useState } from 'react';
import { DB_META, PASSWORD_OPTIONAL } from '../types';
import type { CreateInstanceInput, DbInstance, VersionInfo } from '../types';
import { Button, Dialog, DialogClose, DialogTitle, Field } from './ui';

interface Props {
  open: boolean;
  versions: VersionInfo[];
  instances: DbInstance[];
  initialVersion?: string;
  onOpen: (open: boolean) => void;
  onCreate: (input: CreateInstanceInput) => Promise<void>;
}

export function CreateDialog({ open, versions, instances, initialVersion, onOpen, onCreate }: Props) {
  const installed = versions.filter((version) => version.installed);
  const [step, setStep] = useState(1);
  const [versionId, setVersionId] = useState(initialVersion ?? installed[0]?.id ?? '');
  const [name, setName] = useState('');
  const [port, setPort] = useState(3306);
  const [username, setUsername] = useState('root');
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const selected = versions.find((version) => version.id === versionId);
  const portTaken = instances.some((instance) => instance.port === port);
  const nextPort = useMemo(() => {
    if (!selected) return 3306;
    let candidate = DB_META[selected.kind].defaultPort;
    const used = new Set(instances.map((instance) => instance.port));
    while (used.has(candidate)) candidate += 1;
    return candidate;
  }, [selected, instances]);

  useEffect(() => {
    if (!open) return;
    const id = initialVersion && installed.some((version) => version.id === initialVersion)
      ? initialVersion
      : installed[0]?.id ?? '';
    setVersionId(id);
    setStep(1);
    setError('');
    setPassword('');
  }, [open, initialVersion]);

  useEffect(() => {
    if (!selected) return;
    setPort(nextPort);
    setUsername(
      selected.kind === 'postgres'
        ? 'postgres'
        : selected.kind === 'mariadb'
          ? 'root'
          : 'default',
    );
    setName(`${DB_META[selected.kind].name} 开发库`);
    if (PASSWORD_OPTIONAL.includes(selected.kind)) setPassword('');
  }, [versionId]);

  const passwordOptional = selected ? PASSWORD_OPTIONAL.includes(selected.kind) : false;
  const accountLocked = selected
    ? ['mysql', 'mariadb', 'redis', 'milvus', 'meilisearch', 'influxdb'].includes(selected.kind)
    : false;

  async function submit() {
    if (!selected) return;
    if (!passwordOptional && password.length < 8) {
      setError('密码至少需要 8 个字符');
      return;
    }
    setBusy(true);
    setError('');
    try {
      await onCreate({ versionId, name: name.trim(), port, username: username.trim(), password });
      onOpen(false);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpen}>
      <div className="dialog-head">
        <div>
          <p className="eyebrow">新建实例</p>
          <DialogTitle asChild>
            <h2>创建数据库实例</h2>
          </DialogTitle>
          <p>独立配置，互不干扰。两步完成本地开发环境准备。</p>
        </div>
        <DialogClose asChild>
          <button className="icon-btn" aria-label="关闭"><X size={18} /></button>
        </DialogClose>
      </div>

      <div className="dialog-body">
        <div className="steps">
          <span className={`step ${step >= 1 ? 'active' : ''}`}>
            <b>{step > 1 ? <Check size={12} /> : '1'}</b>
            选择运行时
          </span>
          <span className="line" />
          <span className={`step ${step >= 2 ? 'active' : ''}`}>
            <b>2</b>
            配置实例
          </span>
        </div>

        {step === 1 ? (
          installed.length === 0 ? (
            <div className="empty-state">
              <div>
                <span className="empty-icon"><Database size={20} weight="light" /></span>
                <h3>暂无已安装的运行时</h3>
                <p>请先在数据库目录下载并完成 SHA-256 校验。</p>
              </div>
            </div>
          ) : (
            <div className="runtime-list">
              {installed.map((version) => {
                const meta = DB_META[version.kind];
                return (
                  <button
                    key={version.id}
                    type="button"
                    className={`runtime-option ${versionId === version.id ? 'selected' : ''}`}
                    onClick={() => setVersionId(version.id)}
                  >
                    <span className="db-badge" style={{ '--db-color': meta.color } as React.CSSProperties}>
                      {meta.short}
                    </span>
                    <span>
                      <strong>{meta.name}</strong>
                      <small>{version.version} · {version.channel}</small>
                    </span>
                    {versionId === version.id ? <Check size={15} className="check" /> : null}
                  </button>
                );
              })}
            </div>
          )
        ) : (
          <div className="form-stack">
            <Field label="实例名称">
              <input
                className="input"
                value={name}
                maxLength={40}
                autoFocus
                onChange={(event) => setName(event.target.value)}
              />
            </Field>
            <div className="form-grid">
              <Field label="监听地址" hint="仅限本机访问">
                <input className="input" value="127.0.0.1" disabled />
              </Field>
              <Field
                label="端口号"
                error={portTaken ? '端口已被其他实例预留' : undefined}
                hint={portTaken ? undefined : '端口当前可用'}
              >
                <input
                  className="input"
                  type="number"
                  min={1024}
                  max={65535}
                  value={port}
                  onChange={(event) => setPort(Number(event.target.value))}
                />
              </Field>
            </div>
            <div className="form-grid">
              <Field label="管理员账号" hint={accountLocked ? '该数据库使用固定账号' : undefined}>
                <input
                  className="input"
                  value={username}
                  disabled={accountLocked}
                  onChange={(event) => setUsername(event.target.value)}
                />
              </Field>
              <Field
                label={passwordOptional ? '访问密钥（可选）' : '管理员密码'}
                hint={
                  passwordOptional
                    ? selected?.kind === 'meilisearch'
                      ? '留空则运行在开发模式；填写后作为主密钥'
                      : '该数据库无需密码，可留空'
                    : '至少 8 个字符'
                }
              >
                <input
                  className="input"
                  type="password"
                  value={password}
                  autoComplete="new-password"
                  onChange={(event) => setPassword(event.target.value)}
                />
              </Field>
            </div>
            <p className="form-note">
              {passwordOptional
                ? '访问密钥（如填写）保存在 Windows 凭据保管库，不写入 SQLite、进程参数或启动器日志。'
                : '密码保存在 Windows 凭据保管库，不写入 SQLite、进程参数或启动器日志。'}
            </p>
          </div>
        )}

        {error ? <p className="error-text" style={{ marginTop: 12 }} role="alert">{error}</p> : null}
      </div>

      <div className="dialog-foot">
        <span className="mono muted" style={{ fontSize: 11.5 }}>
          {selected && step === 2 ? `${DB_META[selected.kind].name} ${selected.version} · 127.0.0.1:${port}` : ''}
        </span>
        <div style={{ display: 'flex', gap: 8 }}>
          {step === 2 ? (
            <Button variant="ghost" icon={<ArrowLeft size={15} />} onClick={() => setStep(1)}>
              上一步
            </Button>
          ) : null}
          {step === 1 ? (
            <Button variant="primary" disabled={!selected} onClick={() => setStep(2)}>
              继续配置
              <ArrowRight size={15} />
            </Button>
          ) : (
            <Button
              variant="primary"
              loading={busy}
              disabled={!name.trim() || portTaken}
              icon={<Check size={15} />}
              onClick={submit}
            >
              创建实例
            </Button>
          )}
        </div>
      </div>
    </Dialog>
  );
}
