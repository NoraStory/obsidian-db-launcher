import { Check, Copy, Eye, EyeSlash, QrCode } from '@phosphor-icons/react';
import { QRCodeSVG } from 'qrcode.react';
import { useEffect, useState } from 'react';
import { api } from '../../lib/api';
import { buildConnection, FORMAT_LABEL, formatsFor, MASK } from '../../lib/connection';
import { copyText } from '../../lib/format';
import type { ConnectionFormat, DbInstance } from '../../types';
import { Button, Segmented } from '../ui';

export function ConnectionTab({ instance }: { instance: DbInstance }) {
  const formats = formatsFor(instance.kind);
  const [format, setFormat] = useState<ConnectionFormat>(formats[0]);
  const [password, setPassword] = useState<string | null>(null);
  const [error, setError] = useState('');
  const [copied, setCopied] = useState(false);
  const [revealing, setRevealing] = useState(false);
  const [showQr, setShowQr] = useState(false);

  useEffect(() => {
    setFormat(formatsFor(instance.kind)[0]);
    setPassword(null);
    setError('');
    setCopied(false);
    setShowQr(false);
  }, [instance.id, instance.kind]);

  useEffect(() => {
    if (!password) return;
    const timer = setTimeout(() => setPassword(null), 15000);
    return () => clearTimeout(timer);
  }, [password]);

  const text = buildConnection(instance, password, format);
  const uri = buildConnection(instance, password, 'uri');

  return (
    <div>
      <Segmented
        ariaLabel="连接信息格式"
        value={format}
        onChange={(value) => {
          setFormat(value);
          setCopied(false);
        }}
        options={formats.map((item) => ({ value: item, label: FORMAT_LABEL[item] }))}
      />

      <div className="detail-section">
        <div className="copy-row">
          <code style={{ whiteSpace: 'pre-wrap' }}>{text}</code>
          <Button
            size="sm"
            variant="ghost"
            icon={copied ? <Check size={14} /> : <Copy size={14} />}
            onClick={async () => {
              if (await copyText(text)) {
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
        <h3>管理员密码</h3>
        <p>密码保存在 Windows 凭据保管库，只有点击查看时才会读取，15 秒后自动隐藏。</p>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <code className="mono" style={{ minWidth: 160 }}>{password ?? MASK}</code>
          <Button
            size="sm"
            variant="secondary"
            loading={revealing}
            icon={password ? <EyeSlash size={14} /> : <Eye size={14} />}
            onClick={async () => {
              if (password) {
                setPassword(null);
                return;
              }
              setRevealing(true);
              setError('');
              try {
                setPassword(await api.revealPassword(instance.id));
              } catch (reason) {
                setError(String(reason));
              } finally {
                setRevealing(false);
              }
            }}
          >
            {password ? '隐藏' : '查看密码'}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            disabled={!password}
            icon={<QrCode size={14} />}
            onClick={() => setShowQr((value) => !value)}
          >
            {showQr ? '隐藏二维码' : '显示二维码'}
          </Button>
        </div>
        {error ? <p className="error-text" style={{ marginTop: 8 }}>{error}</p> : null}
      </div>

      {showQr && password ? (
        <div className="detail-section">
          <h3>连接二维码</h3>
          <p className="muted" style={{ marginBottom: 10 }}>二维码包含明文密码，请勿在共享屏幕上展示。</p>
          <div className="qr-wrap">
            <QRCodeSVG value={uri} size={132} />
          </div>
        </div>
      ) : null}

      <p className="form-note" style={{ marginTop: 16 }}>
        所有实例只监听 127.0.0.1。复制到外部工具时请确认目标环境仍然只在本机使用这些凭据。
      </p>
    </div>
  );
}
