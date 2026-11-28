import { Pulse, ArrowUpRight, Clock, Database, DotsThree, FolderOpen, HardDrives, Play, Plus, ShieldCheck, Stop } from '@phosphor-icons/react';
import { DB_META } from '../types';
import type { DbInstance } from '../types';

interface Props { instances: DbInstance[]; dataRoot: string; bytes: number; onCreate: () => void; onStart: (id: string) => void; onStop: (id: string) => void; onSelect: (id: string) => void; onCatalog: () => void; }

function formatUptime(seconds: number) { const h = Math.floor(seconds / 3600); const m = Math.floor(seconds % 3600 / 60); return h ? `${h} 小时 ${m} 分` : `${m} 分钟`; }

export function Dashboard({ instances, dataRoot, bytes, onCreate, onStart, onStop, onSelect, onCatalog }: Props) {
  const running = instances.filter((item) => item.status === 'running').length;
  const memory = instances.reduce((sum, item) => sum + item.memoryBytes, 0);
  return <div className="page dashboard-page">
    <section className="welcome-row"><div className="hero-material" aria-hidden="true"><span className="hero-orbit" /><span className="hero-ridge ridge-one" /><span className="hero-ridge ridge-two" /><i className="hero-glint" /></div><div className="welcome-copy"><p className="eyebrow"><span />本地环境概览</p><h1>你的数据，<em>尽在掌控。</em></h1><p>轻量、隔离、随需启停。为每一次开发，准备好刚刚好的数据库。</p></div><div className="system-ready"><span className="ready-rings"><ShieldCheck size={23} weight="light" /></span><span>环境运行正常<small>所有服务均由本机托管</small></span></div></section>
    <section className="metrics-grid">
      <article className="metric-card featured"><div className="metric-icon"><Database size={22} weight="light" /></div><span>数据库实例</span><strong>{String(instances.length).padStart(2, '0')}<small>个实例</small></strong><p><b>{running}</b> 个正在运行</p><svg viewBox="0 0 180 38" preserveAspectRatio="none"><defs><linearGradient id="chartFill" x1="0" y1="0" x2="0" y2="1"><stop stopColor="#7fd9bd" stopOpacity=".2"/><stop offset="1" stopColor="#7fd9bd" stopOpacity="0"/></linearGradient></defs><path className="area" d="M0 32 C22 29 23 23 44 26 S70 30 87 17 S115 21 128 12 S153 16 180 3 L180 38 L0 38Z"/><path d="M0 32 C22 29 23 23 44 26 S70 30 87 17 S115 21 128 12 S153 16 180 3"/></svg></article>
      <article className="metric-card"><div className="metric-icon amber"><Pulse size={22} weight="light" /></div><span>活跃服务</span><strong>{String(running).padStart(2, '0')}<small>个进程</small></strong><p>监听于本地回环地址</p><div className="mini-nodes">{instances.slice(0, 4).map((item) => <i key={item.id} className={item.status === 'running' ? 'on' : ''} />)}</div></article>
      <article className="metric-card"><div className="metric-icon steel"><HardDrives size={22} weight="light" /></div><span>内存占用</span><strong>{(memory / 1024 / 1024).toFixed(0)}<small>MB</small></strong><p>所有运行实例合计</p><div className="memory-bars">{[42, 58, 38, 72, 62, 79, 55, 66, 86, 61, 48, 58].map((h, i) => <i key={i} style={{ height: `${h}%` }} />)}</div></article>
    </section>
    <div className="section-heading"><div><h2>数据库实例</h2><span>{instances.length} 个本地实例</span></div><button onClick={onCatalog}>浏览数据库目录<ArrowUpRight size={15} /></button></div>
    <section className="content-split">
      <div className="instance-list">
        {instances.map((item) => { const meta = DB_META[item.kind]; const busy = item.status === 'starting' || item.status === 'stopping'; return <article className={`instance-card ${item.status}`} key={item.id} onClick={() => onSelect(item.id)} tabIndex={0} onKeyDown={(e) => e.key === 'Enter' && onSelect(item.id)}>
          <div className={`db-logo ${item.kind}`} style={{ '--db-color': meta.color } as React.CSSProperties}><span>{meta.short}</span></div>
          <div className="instance-main"><div className="instance-title"><h3>{item.name}</h3><span className={`status ${item.status}`}><i />{item.status === 'running' ? '运行中' : item.status === 'stopped' ? '已停止' : busy ? '处理中' : '异常'}</span></div><p>{meta.name} <b>{item.version}</b><span>•</span>{item.username}</p><div className="connection"><span>127.0.0.1</span><i>:</i><b>{item.port}</b></div></div>
          <div className="instance-meta"><span><Clock size={13} />{item.status === 'running' ? formatUptime(item.uptimeSeconds) : '未运行'}</span><span>{item.status === 'running' ? `${Math.round(item.memoryBytes / 1024 / 1024)} MB` : '—'}</span></div>
          <button className={`power-button ${item.status}`} aria-label={item.status === 'running' ? `停止 ${item.name}` : `启动 ${item.name}`} disabled={busy} onClick={(e) => { e.stopPropagation(); item.status === 'running' ? onStop(item.id) : onStart(item.id); }}>{busy ? <span className="spinner" /> : item.status === 'running' ? <Stop size={16} weight="light" /> : <Play size={16} weight="light" />}</button>
          <button className="more-button" aria-label="实例详情" onClick={(e) => { e.stopPropagation(); onSelect(item.id); }}><DotsThree size={20} /></button>
        </article>; })}
        <button className="add-instance" onClick={onCreate}><span><Plus size={20} weight="light" /></span><div><strong>创建新的数据库实例</strong><p>选择数据库、版本与独立端口</p></div><ArrowUpRight size={18} weight="light" /></button>
      </div>
      <aside className="storage-card"><div className="storage-head"><span><HardDrives size={20} weight="light" /></span><div><h3>本地存储</h3><p>所有数据都在你的掌控之中</p></div></div><div className="storage-visual"><div className="disk-ring"><div><strong>{(bytes / 1024 ** 3).toFixed(1)}</strong><span>GB 已使用</span></div></div></div><div className="storage-path"><FolderOpen size={16} weight="light" /><span>{dataRoot}</span></div><div className="storage-stats"><span>运行时与实例</span><b>{instances.length + 1} 个目录</b></div><div className="storage-stats"><span>网络暴露</span><b className="safe-text">仅本机</b></div><div className="storage-foot"><ShieldCheck size={15} />不安装系统服务 · 不写入注册表</div></aside>
    </section>
  </div>;
}
