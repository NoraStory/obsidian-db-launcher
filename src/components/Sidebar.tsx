import { Package, Download, GearSix, GridFour, Plus, Stack } from '@phosphor-icons/react';
import { motion } from 'motion/react';
import type { Page } from '../types';

interface Props { page: Page; onPage: (page: Page) => void; onCreate: () => void; running: number; }
const nav = [
  { id: 'overview' as const, label: '工作台', icon: GridFour },
  { id: 'catalog' as const, label: '数据库目录', icon: Stack },
  { id: 'downloads' as const, label: '下载任务', icon: Download },
];

export function Sidebar({ page, onPage, onCreate, running }: Props) {
  return <aside className="sidebar">
    <div className="brand"><span className="brand-mark"><i /><i /><i /></span><span>OBSIDIAN<small>DATABASE STUDIO</small></span></div>
    <div className="workspace"><span className="workspace-icon"><Package size={17} weight="light" /></span><span>本地工作区<small>LOCAL WORKSPACE</small></span><span className="online-dot" /></div>
    <button className="create-primary" onClick={onCreate}><Plus size={17} weight="light" />新建数据库实例<span>⌘ N</span></button>
    <nav className="nav-list" aria-label="主导航">
      <p>管理</p>
      {nav.map(({ id, label, icon: Icon }) => <button key={id} className={page === id ? 'active' : ''} aria-current={page === id ? 'page' : undefined} onClick={() => onPage(id)}>{page === id && <motion.span className="nav-active-bg" layoutId="active-navigation" transition={{ type: 'spring', stiffness: 420, damping: 34 }} />}<Icon size={19} weight="light" /><span>{label}</span>{id === 'overview' && running > 0 && <b>{running}</b>}</button>)}
      <p>系统</p>
      <button className={page === 'settings' ? 'active' : ''} aria-current={page === 'settings' ? 'page' : undefined} onClick={() => onPage('settings')}>{page === 'settings' && <motion.span className="nav-active-bg" layoutId="active-navigation" transition={{ type: 'spring', stiffness: 420, damping: 34 }} />}<GearSix size={19} weight="light" /><span>设置</span></button>
    </nav>
    <div className="sidebar-foot">
      <div className="local-card"><div className="local-orbit"><span /></div><strong>完全本地运行</strong><p>数据不离开你的设备<br />连接仅绑定 127.0.0.1</p><span className="secure-line"><i />本地环境受保护</span></div>
      <div className="version-line"><span>OBSIDIAN ENGINE</span><span>v0.1.0</span></div>
    </div>
  </aside>;
}
