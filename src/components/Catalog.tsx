import { DownloadSimple, Check, MagnifyingGlass, Plus, ShieldCheck, Trash } from '@phosphor-icons/react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { DB_META } from '../types';
import type { DatabaseKind, VersionInfo } from '../types';

interface Props { versions: VersionInfo[]; onInstall: (id: string) => void; onCreate: (id?: string) => void; onUninstall: (id: string) => void; }

export function Catalog({ versions, onInstall, onCreate, onUninstall }: Props) {
  const [filter, setFilter] = useState<DatabaseKind | 'all'>('all');
  const [query, setQuery] = useState('');
  const searchRef = useRef<HTMLInputElement>(null);
  useEffect(() => { const focusSearch = () => searchRef.current?.focus(); window.addEventListener('obsidian:focus-search', focusSearch); return () => window.removeEventListener('obsidian:focus-search', focusSearch); }, []);
  const filtered = useMemo(() => versions.filter((v) => (filter === 'all' || v.kind === filter) && `${v.version} ${DB_META[v.kind].name}`.toLowerCase().includes(query.toLowerCase())), [versions, filter, query]);
  return <div className="page catalog-page">
    <section className="page-title"><div><p className="eyebrow"><span />经过验证的官方发行版</p><h1>数据库目录</h1><p>按需下载，多版本共存。每个运行时都可被多个隔离实例复用。</p></div><div className="catalog-assurance"><ShieldCheck size={20} weight="light" /><span>SHA-256 完整性校验<small>仅展示维护中的版本</small></span></div></section>
    <div className="catalog-tools"><div className="filter-tabs">{(['all', 'mysql', 'postgres', 'mongodb', 'redis'] as const).map((kind) => <button key={kind} onClick={() => setFilter(kind)} className={filter === kind ? 'active' : ''}>{kind === 'all' ? '全部数据库' : DB_META[kind].name}<span>{kind === 'all' ? versions.length : versions.filter((v) => v.kind === kind).length}</span></button>)}</div><label className="search-box"><MagnifyingGlass size={17} weight="light" /><input ref={searchRef} value={query} onChange={(e) => setQuery(e.target.value)} placeholder="搜索版本…" /></label></div>
    <div className="catalog-grid">{filtered.map((item) => { const meta = DB_META[item.kind]; return <article className="version-card" key={item.id}><div className="version-card-top"><div className={`db-logo ${item.kind}`} style={{ '--db-color': meta.color } as React.CSSProperties}><span>{meta.short}</span></div><span className="channel-tag">{item.channel}</span></div><h2>{meta.name}</h2><div className="version-number">{item.version}</div><p>{item.note ?? '官方 Windows x64 便携运行时，支持多实例隔离部署。'}</p><div className="version-details"><span>架构<b>Windows x64</b></span><span>安装包<b>{item.size ? `${(item.size / 1024 / 1024).toFixed(0)} MB` : '软件源'}</b></span></div><div className="version-actions">{item.installed ? <><span className="installed-label"><Check size={15} />已就绪</span><button className="button-primary small" onClick={() => onCreate(item.id)}><Plus size={15} />创建实例</button><button className="icon-button runtime-remove" title="卸载共享运行时" aria-label={`卸载 ${meta.name} ${item.version} 运行时`} onClick={() => { if (confirm(`确定卸载 ${meta.name} ${item.version} 运行时？仅无实例引用时可卸载，实例数据不会被删除。`)) onUninstall(item.id); }}><Trash size={15} /></button></> : <button className="download-button" onClick={() => onInstall(item.id)}><DownloadSimple size={16} weight="light" />{item.kind === 'redis' ? '检测并配置' : '下载运行时'}<span>→</span></button>}</div></article>; })}</div>
    {filtered.length === 0 && <div className="empty-state"><MagnifyingGlass size={30} weight="light" /><h3>没有找到匹配的版本</h3><p>尝试更换数据库类型或搜索关键词。</p></div>}
  </div>;
}
