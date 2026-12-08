import { ShieldCheck } from '@phosphor-icons/react';
import { api } from '../lib/api';
import { UninstallPanel } from './UninstallPanel';

export function UninstallScreen() {
  return (
    <div className="uninstall-screen">
      <aside className="uninstall-hero">
        <div className="brand uninstall-brand">
          <span className="brand-mark" aria-hidden="true"><i /><i /><i /></span>
          <span className="brand-copy">
            <strong>OBSIDIAN</strong>
            <small>DATABASE STUDIO</small>
          </span>
        </div>
        <h1>卸载<br /><em>Obsidian DB</em></h1>
        <p>应用文件会被移除。数据库数据可以选择保留，方便下次安装继续使用。</p>
        <div className="uninstall-note">
          <ShieldCheck size={15} weight="light" />
          <span>只有勾选确认后才会删除数据目录。</span>
        </div>
      </aside>

      <main className="uninstall-main">
        <section className="panel uninstall-card">
          <UninstallPanel onCancel={() => { void api.quitApp(); }} />
        </section>
      </main>
    </div>
  );
}
