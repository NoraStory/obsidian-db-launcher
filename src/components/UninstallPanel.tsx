import { Database, Trash } from '@phosphor-icons/react';
import { useEffect, useState } from 'react';
import { api } from '../lib/api';
import { formatBytes } from '../lib/format';
import type { UninstallInfo } from '../types';
import { Button } from './ui';

export function UninstallPanel({ onCancel }: { onCancel?: () => void }) {
  const [info, setInfo] = useState<UninstallInfo>();
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState('');
  const [deleteData, setDeleteData] = useState(false);
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState('');

  useEffect(() => {
    let disposed = false;
    api
      .uninstallInfo()
      .then((next) => {
        if (!disposed) setInfo(next);
      })
      .catch((reason) => {
        if (!disposed) setLoadError(String(reason));
      })
      .finally(() => {
        if (!disposed) setLoading(false);
      });
    return () => {
      disposed = true;
    };
  }, []);

  async function confirm() {
    setBusy(true);
    setActionError('');
    try {
      await api.uninstall(deleteData);
    } catch (reason) {
      setBusy(false);
      setActionError(String(reason));
    }
  }

  if (loading) {
    return (
      <div className="uninstall-panel">
        <p className="uninstall-loading">正在读取安装信息…</p>
      </div>
    );
  }

  if (loadError || !info) {
    return (
      <div className="uninstall-panel">
        <p className="eyebrow">卸载应用</p>
        <h2>无法卸载</h2>
        <p className="error-text">{loadError || '没有读取到安装信息'}</p>
        <div className="uninstall-actions">
          {onCancel ? <Button variant="secondary" onClick={onCancel}>关闭</Button> : null}
        </div>
      </div>
    );
  }

  return (
    <div className="uninstall-panel">
      <p className="eyebrow">卸载应用</p>
      <h2>卸载 Obsidian DB</h2>
      <p className="hint">应用文件、快捷方式和卸载注册项会被移除。数据库数据可以选择保留，下次安装后仍可继续使用。</p>

      <div className="uninstall-summary">
        <div>
          <span>安装目录</span>
          <code title={info.installDir}>{info.installDir}</code>
          <b>{formatBytes(info.installBytes)}</b>
        </div>
        <div>
          <span>数据目录</span>
          <code title={info.dataRoot}>{info.dataRoot}</code>
          <b>{info.dataExists ? formatBytes(info.dataBytes) : '不存在'}</b>
        </div>
      </div>

      <div className="uninstall-choices">
        <button
          type="button"
          className={`uninstall-choice ${!deleteData ? 'selected' : ''}`}
          disabled={busy}
          onClick={() => {
            setDeleteData(false);
            setConfirmed(false);
          }}
        >
          <span className="choice-icon"><Database size={18} weight="light" /></span>
          <span className="choice-copy">
            <strong>保留数据库数据</strong>
            <small>只删除应用与快捷方式，实例、数据和备份缓存继续保留在数据目录（默认为安装目录下的 data 文件夹）。</small>
          </span>
          <span className="choice-radio" />
        </button>

        <button
          type="button"
          className={`uninstall-choice danger ${deleteData ? 'selected' : ''}`}
          disabled={busy || !info.dataExists}
          onClick={() => setDeleteData(true)}
        >
          <span className="choice-icon"><Trash size={18} weight="light" /></span>
          <span className="choice-copy">
            <strong>同时删除数据库数据</strong>
            <small>
              {info.dataExists
                ? '永久删除所有实例、运行时、下载缓存和元数据，无法恢复。'
                : '当前数据目录不存在，没有可删除的数据库数据。'}
            </small>
          </span>
          <span className="choice-radio" />
        </button>
      </div>

      {deleteData ? (
        <label className="confirm-row">
          <input
            type="checkbox"
            className="checkbox"
            checked={confirmed}
            onChange={(event) => setConfirmed(event.target.checked)}
          />
          <span>我确认永久删除 <code>{info.dataRoot}</code> 中的全部数据库数据。</span>
        </label>
      ) : null}

      {actionError ? <p className="error-text">{actionError}</p> : null}
      {busy ? (
        <p className="uninstall-busy">
          <span className="spinner" />
          正在停止运行中的实例并准备卸载，应用即将退出…
        </p>
      ) : null}

      <div className="uninstall-actions">
        {onCancel ? (
          <Button variant="ghost" onClick={onCancel} disabled={busy}>
            取消
          </Button>
        ) : null}
        <Button
          variant="danger"
          loading={busy}
          disabled={deleteData && !confirmed}
          onClick={confirm}
        >
          {deleteData ? '卸载并删除数据' : '卸载应用'}
        </Button>
      </div>
    </div>
  );
}
