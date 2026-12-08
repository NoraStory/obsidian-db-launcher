import {
  DownloadSimple,
  FolderOpen,
  GearSix,
  GridFour,
  Package,
  Plus,
  Stack,
} from '@phosphor-icons/react';
import { motion } from 'motion/react';
import type { Page } from '../types';
import { Button, GlassSurface } from './ui';

interface Props {
  page: Page;
  onPage: (page: Page) => void;
  onCreate: () => void;
  running: number;
  activeDownloads: number;
}

const nav: { id: Page; label: string; icon: typeof GridFour }[] = [
  { id: 'overview', label: '工作台', icon: GridFour },
  { id: 'instances', label: '数据库实例', icon: FolderOpen },
  { id: 'catalog', label: '数据库目录', icon: Stack },
  { id: 'downloads', label: '下载任务', icon: DownloadSimple },
];

export function Sidebar({ page, onPage, onCreate, running, activeDownloads }: Props) {
  return (
    <aside className="sidebar">
      <GlassSurface radius={28} bezel={20} blur={3} variant="clear" />
      <div className="sidebar-inner">
      <div className="brand">
        <span className="brand-mark" aria-hidden="true"><i /><i /><i /></span>
        <span className="brand-copy">
          <strong>OBSIDIAN</strong>
          <small>DATABASE STUDIO</small>
        </span>
      </div>

      <div className="workspace">
        <span className="workspace-icon"><Package size={15} weight="light" /></span>
        <span className="workspace-copy">
          <span>本地工作区</span>
          <small>LOCAL WORKSPACE</small>
        </span>
      </div>

      <div style={{ marginTop: 12 }}>
        <Button variant="primary" block icon={<Plus size={15} />} onClick={onCreate}>
          新建数据库实例
        </Button>
      </div>

      <nav className="nav-list" aria-label="主导航">
        <p className="nav-label">管理</p>
        {nav.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            className={`nav-item ${page === id ? 'active' : ''}`}
            aria-current={page === id ? 'page' : undefined}
            onClick={() => onPage(id)}
          >
            {page === id ? (
              <motion.span
                layoutId="nav-pill"
                className="nav-pill"
                transition={{ type: 'spring', stiffness: 420, damping: 34 }}
              />
            ) : null}
            <Icon size={17} weight="light" />
            <span>{label}</span>
            {id === 'instances' && running > 0 ? <b className="nav-badge">{running}</b> : null}
            {id === 'downloads' && activeDownloads > 0 ? <b className="nav-badge">{activeDownloads}</b> : null}
          </button>
        ))}
        <p className="nav-label">系统</p>
        <button
          className={`nav-item ${page === 'settings' ? 'active' : ''}`}
          aria-current={page === 'settings' ? 'page' : undefined}
          onClick={() => onPage('settings')}
        >
          {page === 'settings' ? (
            <motion.span
              layoutId="nav-pill"
              className="nav-pill"
              transition={{ type: 'spring', stiffness: 420, damping: 34 }}
            />
          ) : null}
          <GearSix size={17} weight="light" />
          <span>设置</span>
        </button>
      </nav>

      <div className="sidebar-foot">
        <p className="side-note">
          <strong>完全本地运行</strong>
          连接仅绑定 127.0.0.1，密码保存在 Windows 凭据保管库。
        </p>
        <div className="version-line">
          <span>OBSIDIAN ENGINE</span>
          <span>v0.1.0</span>
        </div>
      </div>
      </div>
    </aside>
  );
}
