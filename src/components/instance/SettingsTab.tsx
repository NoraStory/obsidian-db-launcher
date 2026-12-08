import { Copy, Key, Network } from '@phosphor-icons/react';
import { useEffect, useState } from 'react';
import { copyText } from '../../lib/format';
import { PASSWORD_OPTIONAL } from '../../types';
import type { DbInstance } from '../../types';
import { Button, Field } from '../ui';

interface Props {
  instance: DbInstance;
  onPort: (id: string, port: number) => Promise<void>;
  onPassword: (id: string, oldPassword: string, newPassword: string) => Promise<void>;
}

export function SettingsTab({ instance, onPort, onPassword }: Props) {
  const [port, setPort] = useState(instance.port);
  const [oldPassword, setOldPassword] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [busy, setBusy] = useState<'port' | 'password' | ''>('');
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setPort(instance.port);
    setMessage('');
    setError('');
  }, [instance.id, instance.port]);

  async function applyPort() {
    setBusy('port');
    setError('');
    setMessage('');
    try {
      await onPort(instance.id, port);
      setMessage('端口已更新');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy('');
    }
  }

  async function applyPassword() {
    setBusy('password');
    setError('');
    setMessage('');
    try {
      await onPassword(instance.id, oldPassword, newPassword);
      setOldPassword('');
      setNewPassword('');
      setMessage('管理员密码已更新');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy('');
    }
  }

  return (
    <div>
      <section className="detail-section" style={{ marginTop: 0 }}>
        <h3><Network size={15} weight="light" />网络配置</h3>
        <p>修改端口会重启实例，失败时自动恢复原配置。监听地址固定为 127.0.0.1。</p>
        <div className="inline-form">
          <Field label="固定端口">
            <input
              className="input"
              type="number"
              min={1024}
              max={65535}
              value={port}
              onChange={(event) => setPort(Number(event.target.value))}
            />
          </Field>
          <Button
            size="sm"
            variant="primary"
            loading={busy === 'port'}
            disabled={port === instance.port || port < 1024 || port > 65535}
            onClick={applyPort}
          >
            应用端口
          </Button>
        </div>
      </section>

      <section className="detail-section">
        <h3><Key size={15} weight="light" />修改管理员密码</h3>
        {PASSWORD_OPTIONAL.includes(instance.kind) ? (
          <p>该数据库没有传统账号密码体系（访问密钥在创建时指定），不支持在线修改。</p>
        ) : (
          <>
            <p>通过数据库客户端安全修改，密码不会出现在进程参数中。仅运行中的实例可以修改。</p>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <Field label="当前密码">
                <input
                  className="input"
                  type="password"
                  value={oldPassword}
                  autoComplete="current-password"
                  onChange={(event) => setOldPassword(event.target.value)}
                />
              </Field>
              <Field label="新密码（至少 8 位）">
                <input
                  className="input"
                  type="password"
                  value={newPassword}
                  autoComplete="new-password"
                  onChange={(event) => setNewPassword(event.target.value)}
                />
              </Field>
              <Button
                size="sm"
                variant="primary"
                style={{ alignSelf: 'flex-end' }}
                loading={busy === 'password'}
                disabled={instance.status !== 'running' || newPassword.length < 8 || !oldPassword}
                onClick={applyPassword}
              >
                更新密码
              </Button>
            </div>
          </>
        )}
      </section>

      <section className="detail-section">
        <h3>运行信息</h3>
        <div className="copy-row" style={{ marginBottom: 8 }}>
          <code>{instance.runtimeId}</code>
          <Button
            size="sm"
            variant="ghost"
            icon={<Copy size={14} />}
            onClick={async () => {
              if (await copyText(instance.runtimeId)) {
                setCopied(true);
                setTimeout(() => setCopied(false), 1500);
              }
            }}
          >
            {copied ? '已复制' : '复制'}
          </Button>
        </div>
        <p className="mono muted" style={{ fontSize: 11, wordBreak: 'break-all' }}>{instance.root}</p>
      </section>

      {message ? <p className="muted" style={{ fontSize: 12 }}>{message}</p> : null}
      {error ? <p className="error-text">{error}</p> : null}
    </div>
  );
}
