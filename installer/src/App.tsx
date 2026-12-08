import {
  ArrowRight,
  Check,
  CheckCircle,
  FolderOpen,
  Minus,
  Play,
  ShieldCheck,
  WarningCircle,
  X,
} from '@phosphor-icons/react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useMemo, useState } from 'react';
import { api, onInstallProgress } from './api';
import type { InstallResult, InstallerInfo } from './api';
import { GlassSurface } from './GlassSurface';

type Phase = 'setup' | 'installing' | 'done' | 'error';

const FALLBACK_INFO: InstallerInfo = {
  version: '0.1.0',
  payloadBytes: 12_367_360,
  defaultDir: '%LOCALAPPDATA%\\Programs\\Obsidian DB',
};

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '—';
  const mb = bytes / 1024 / 1024;
  return `${mb.toFixed(1)} MB`;
}

const STEPS = [
  { key: 'write', label: '写入应用文件', at: 20 },
  { key: 'shortcut', label: '创建快捷方式', at: 55 },
  { key: 'registry', label: '注册卸载信息', at: 88 },
];

export function App() {
  const [info, setInfo] = useState<InstallerInfo>(FALLBACK_INFO);
  const [dir, setDir] = useState('');
  const [desktop, setDesktop] = useState(true);
  const [phase, setPhase] = useState<Phase>('setup');
  const [percent, setPercent] = useState(0);
  const [message, setMessage] = useState('准备安装');
  const [result, setResult] = useState<InstallResult>();
  const [error, setError] = useState('');
  const [launched, setLaunched] = useState(false);

  useEffect(() => {
    api
      .info()
      .then((next) => {
        setInfo(next);
        setDir(next.defaultDir);
      })
      .catch(() => {
        setDir(FALLBACK_INFO.defaultDir);
      });
    return onInstallProgress((progress) => {
      setPercent(progress.percent);
      setMessage(progress.message);
    });
  }, []);

  const isDesktopRuntime = '__TAURI_INTERNALS__' in window;

  async function browse() {
    try {
      const chosen = await api.chooseDir(dir);
      if (chosen) setDir(chosen);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function startInstall() {
    if (!dir.trim()) {
      setError('请选择安装目录');
      return;
    }
    setPhase('installing');
    setPercent(0);
    setMessage('正在准备安装');
    setError('');
    try {
      const installed = await api.install(dir.trim(), desktop);
      setResult(installed);
      setPercent(100);
      setMessage('安装完成');
      setPhase('done');
    } catch (reason) {
      setError(String(reason));
      setPhase('error');
    }
  }

  async function launch() {
    if (!result) return;
    try {
      await api.launch(result.exe);
      setLaunched(true);
    } catch (reason) {
      setError(String(reason));
    }
  }

  const size = useMemo(() => formatBytes(info.payloadBytes), [info.payloadBytes]);

  return (
    <div className="installer">
      <header className="titlebar" data-tauri-drag-region>
        <div className="titlebar-brand" data-tauri-drag-region>
          <span className="mark" aria-hidden="true"><i /><i /><i /></span>
          <span>OBSIDIAN DB</span>
          <em>SETUP</em>
        </div>
        <div className="window-controls">
          <button
            type="button"
            aria-label="最小化"
            onClick={() => {
              if (isDesktopRuntime) getCurrentWindow().minimize();
            }}
          >
            <Minus size={15} />
          </button>
          <button
            type="button"
            aria-label="关闭"
            className="close"
            onClick={() => {
              if (isDesktopRuntime) getCurrentWindow().close();
            }}
          >
            <X size={15} />
          </button>
        </div>
      </header>

      <div className="installer-body">
        <aside className="hero">
          <div className="hero-brand">
            <span className="mark large" aria-hidden="true"><i /><i /><i /></span>
            <span>OBSIDIAN<small>DATABASE STUDIO</small></span>
          </div>
          <h1>安装<br /><em>Obsidian DB</em></h1>
          <p>Windows 本地数据库工作台。MySQL、PostgreSQL、MongoDB 与 Redis，不依赖 Docker 或 WSL。</p>
          <ul className="hero-list">
            <li><Check size={13} />独立实例目录与端口</li>
            <li><Check size={13} />密码保存在 Windows 凭据保管库</li>
            <li><Check size={13} />安装后可直接从开始菜单启动</li>
          </ul>
          <div className="hero-pill">
            <GlassSurface radius={999} bezel={8} blur={2} variant="clear" />
            <span>v{info.version}</span>
            <i />
            <span>{size}</span>
          </div>
        </aside>

        <main className="stage">
          {phase === 'setup' ? (
            <section className="card">
              <p className="eyebrow">安装位置</p>
              <h2>选择安装目录</h2>
              <p className="hint">应用会安装到所选目录，并生成 Uninstall.exe。卸载时可选择保留或删除数据库数据。</p>

              <label className="dir-field">
                <GlassSurface radius={999} bezel={10} blur={10} variant="tint" />
                <FolderOpen size={17} />
                <input
                  value={dir}
                  onChange={(event) => setDir(event.target.value)}
                  spellCheck={false}
                  placeholder="选择安装目录"
                  title={dir}
                />
                <button type="button" onClick={browse}>浏览</button>
              </label>
              <p className="micro path-preview" title={dir}>
                将安装到：<code>{dir}</code>
              </p>
              <p className="micro">建议使用当前用户可写目录；写入 Program Files 需要管理员权限。数据库数据默认保存在安装目录的 data 文件夹。</p>

              <div className="options">
                <label className="option-row">
                  <input
                    type="checkbox"
                    className="checkbox"
                    checked={desktop}
                    onChange={(event) => setDesktop(event.target.checked)}
                  />
                  <span>
                    <strong>创建桌面快捷方式</strong>
                    <small>开始菜单快捷方式会始终创建</small>
                  </span>
                </label>
                <div className="option-row static">
                  <ShieldCheck size={17} />
                  <span>
                    <strong>数据保存在安装目录下</strong>
                    <small>数据库运行时与实例数据默认写入安装目录的 data 文件夹，不占用 C 盘</small>
                  </span>
                </div>
              </div>

              {error ? <p className="error-text">{error}</p> : null}

              <div className="card-actions">
                <button
                  type="button"
                  className="btn btn--ghost"
                  onClick={() => {
                    if (isDesktopRuntime) getCurrentWindow().close();
                  }}
                >
                  取消
                </button>
                <button type="button" className="btn btn--primary" onClick={startInstall}>
                  开始安装
                  <ArrowRight size={15} />
                </button>
              </div>
            </section>
          ) : null}

          {phase === 'installing' ? (
            <section className="card">
              <p className="eyebrow">正在安装</p>
              <h2>准备本地运行环境</h2>
              <p className="hint">安装过程只会写入应用文件、快捷方式和卸载信息。</p>

              <div className="progress" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent}>
                <i style={{ width: `${percent}%` }} />
              </div>
              <div className="progress-meta">
                <span>{message}</span>
                <b>{percent}%</b>
              </div>

              <ul className="steps">
                {STEPS.map((step) => {
                  const state = percent >= step.at ? 'done' : percent >= step.at - 20 ? 'active' : 'idle';
                  return (
                    <li key={step.key} className={state}>
                      <span className="step-dot">{state === 'done' ? <Check size={11} /> : null}</span>
                      {step.label}
                    </li>
                  );
                })}
              </ul>
            </section>
          ) : null}

          {phase === 'done' && result ? (
            <section className="card">
              <span className="result-icon"><CheckCircle size={28} weight="light" /></span>
              <p className="eyebrow">安装完成</p>
              <h2>Obsidian DB 已就绪</h2>
              <p className="hint">从桌面或开始菜单启动，也可以直接在这里打开。</p>
              <code className="install-path">{result.path}</code>
              <p className="micro">数据库数据仍保存在 %LOCALAPPDATA%\ObsidianDB\Data，升级安装不会覆盖。</p>
              {error ? <p className="error-text">{error}</p> : null}
              <div className="card-actions">
                <button
                  type="button"
                  className="btn btn--ghost"
                  onClick={() => {
                    if (isDesktopRuntime) getCurrentWindow().close();
                  }}
                >
                  完成
                </button>
                <button type="button" className="btn btn--primary" onClick={launch} disabled={launched}>
                  <Play size={14} />
                  {launched ? '已启动' : '启动 Obsidian DB'}
                </button>
              </div>
            </section>
          ) : null}

          {phase === 'error' ? (
            <section className="card">
              <span className="result-icon error"><WarningCircle size={28} weight="light" /></span>
              <p className="eyebrow">安装未完成</p>
              <h2>遇到一个问题</h2>
              <p className="hint">安装目录可能不可写，或应用仍在运行。处理后可以重试。</p>
              <p className="error-text">{error}</p>
              <div className="card-actions">
                <button type="button" className="btn btn--ghost" onClick={() => { setPhase('setup'); setError(''); }}>
                  返回
                </button>
                <button type="button" className="btn btn--primary" onClick={startInstall}>
                  重试安装
                  <ArrowRight size={15} />
                </button>
              </div>
            </section>
          ) : null}
        </main>
      </div>
    </div>
  );
}
