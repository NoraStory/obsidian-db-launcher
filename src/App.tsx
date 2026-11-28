import { Bell, CheckCircle, Command, MagnifyingGlass, Plus, WarningCircle } from '@phosphor-icons/react';
import { AnimatePresence, motion } from 'motion/react';
import { useCallback, useEffect, useState } from 'react';
import { Catalog } from './components/Catalog';
import { CreateDialog } from './components/CreateDialog';
import { Dashboard } from './components/Dashboard';
import { Downloads } from './components/Downloads';
import { InstanceDetail } from './components/InstanceDetail';
import { ImportDialog } from './components/ImportDialog';
import { Settings } from './components/Settings';
import { Sidebar } from './components/Sidebar';
import { api, isDesktop, onDashboardChanged } from './lib/api';
import type { AppSettings, DashboardData, Page } from './types';
import './styles.css';

const emptyData: DashboardData = { instances: [], versions: [], downloads: [], settings: { dataRoot: '', downloadSource: 'auto', autoStart: false, minimizeToTray: true, reducedEffects: false }, dataRootBytes: 0 };
const titles: Record<Page, string> = { overview: '工作台', catalog: '数据库目录', downloads: '下载任务', settings: '设置' };

export default function App() {
  const [data, setData] = useState<DashboardData>(emptyData);
  const [loading, setLoading] = useState(true);
  const [page, setPage] = useState<Page>('overview');
  const [createOpen, setCreateOpen] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [initialVersion, setInitialVersion] = useState<string>();
  const [selectedId, setSelectedId] = useState<string>();
  const [toast, setToast] = useState<{ text: string; error?: boolean }>();
  const refresh = useCallback(async () => { try { setData(await api.dashboard()); } catch (e) { setToast({ text: String(e), error: true }); } finally { setLoading(false); } }, []);
  useEffect(() => { refresh(); return onDashboardChanged(refresh); }, [refresh]);
  useEffect(() => { const handler = (event: KeyboardEvent) => { if ((event.ctrlKey || event.metaKey) && ['n', 'k'].includes(event.key.toLowerCase())) { event.preventDefault(); if (event.key.toLowerCase() === 'n') openCreate(); else { setPage('catalog'); setTimeout(() => window.dispatchEvent(new Event('obsidian:focus-search')), 0); } } }; window.addEventListener('keydown', handler); return () => window.removeEventListener('keydown', handler); }, []);
  useEffect(() => { if (!toast) return; const timer = setTimeout(() => setToast(undefined), 3200); return () => clearTimeout(timer); }, [toast]);
  function openCreate(versionId?: string) { setInitialVersion(versionId); setCreateOpen(true); }
  async function action(callback: () => Promise<unknown>, message: string) { try { await callback(); await refresh(); setToast({ text: message }); } catch (e) { setToast({ text: String(e), error: true }); } }
  const selected = data.instances.find((item) => item.id === selectedId);
  const running = data.instances.filter((item) => item.status === 'running').length;
  return <div className={`app-shell ${data.settings.reducedEffects ? 'reduced-effects' : ''}`}>
    <div className="backdrop-scene" aria-hidden="true"><span className="scene-arch arch-one" /><span className="scene-arch arch-two" /><span className="light-shaft shaft-one" /><span className="light-shaft shaft-two" /></div><div className="ambient ambient-one" /><div className="ambient ambient-two" /><div className="ambient ambient-three" /><div className="noise" />
    <Sidebar page={page} onPage={setPage} onCreate={() => openCreate()} running={running} />
    <main className="main-shell">
      <header className="topbar"><div className="breadcrumb"><span>本地工作区</span><i>/</i><strong>{titles[page]}</strong></div><div className="topbar-actions"><button className="quick-search" onClick={() => { setPage('catalog'); setTimeout(() => window.dispatchEvent(new Event('obsidian:focus-search')), 0); }}><MagnifyingGlass size={16} weight="light" /><span>快速查找</span><kbd>Ctrl K</kbd></button><span className="topbar-divider" /><button className="icon-button notification-button" aria-label="查看下载任务" onClick={() => setPage('downloads')}><Bell size={18} weight="light" />{data.downloads.length > 0 && <i />}</button><button className="header-create" onClick={() => openCreate()}><Plus size={16} />新建实例</button></div></header>
      <div className="page-scroll">{loading ? <div className="loading-state"><span className="brand-mark large"><i /><i /><i /></span><p>正在连接本地引擎…</p></div> : <AnimatePresence mode="wait" initial={false}>
        <motion.div className="page-transition" key={page} initial={{ opacity: 0, y: 10, scale: .996 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: -5, scale: .998, transition: { duration: .14, ease: 'easeOut' } }} transition={{ duration: .38, ease: [.22, 1, .36, 1] }}>
          {page === 'overview' && <Dashboard instances={data.instances} dataRoot={data.settings.dataRoot} bytes={data.dataRootBytes} onCreate={() => openCreate()} onStart={(id) => action(() => api.start(id), '实例启动命令已提交')} onStop={(id) => action(() => api.stop(id), '实例停止命令已提交')} onSelect={setSelectedId} onCatalog={() => setPage('catalog')} />}
          {page === 'catalog' && <Catalog versions={data.versions} onInstall={(id) => action(() => api.install(id), '下载任务已开始')} onCreate={openCreate} onUninstall={(id) => action(() => api.uninstallRuntime(id), '共享运行时已卸载')} />}
          {page === 'downloads' && <Downloads tasks={data.downloads} onCancel={(id) => action(() => api.cancelDownload(id), '下载已取消')} onPause={(id) => action(() => api.pauseDownload(id), '下载已暂停，可稍后继续')} onResume={(id) => action(() => api.resumeDownload(id), '已从断点继续下载')} />}
          {page === 'settings' && <Settings settings={data.settings} onImport={() => setImportOpen(true)} onSave={async (settings: AppSettings) => action(() => api.saveSettings(settings), '设置已保存')} />}
        </motion.div>
      </AnimatePresence>}</div>
      <footer className="statusbar"><div><span className="online-dot" /><span>本地引擎已连接</span><i /> <span>{running} 个服务运行中</span></div><div><span>127.0.0.1</span><i /><span>{isDesktop ? 'TAURI / WINDOWS' : 'UI PREVIEW'}</span><Command size={12} /></div></footer>
    </main>
    <CreateDialog open={createOpen} versions={data.versions} instances={data.instances} initialVersion={initialVersion} onOpen={setCreateOpen} onCreate={async (input) => { await api.create(input); await refresh(); setToast({ text: `实例“${input.name}”已创建` }); }} />
    <InstanceDetail instance={selected} onClose={() => setSelectedId(undefined)} onStart={(id) => action(() => api.start(id), '实例启动命令已提交')} onStop={(id) => action(() => api.stop(id), '实例停止命令已提交')} onDelete={(id) => action(() => api.remove(id), '实例已删除')} onPort={async (id, port) => { await api.changePort(id, port); await refresh(); }} onPassword={async (id, oldPassword, newPassword) => { await api.changePassword(id, oldPassword, newPassword); }} onExport={async (id) => { try { const exported = await api.exportInstance(id); if (exported) setToast({ text: '备份已导出，可迁移到其他 Windows 电脑' }); return exported; } catch (e) { setToast({ text: String(e), error: true }); return false; } }} />
    <ImportDialog open={importOpen} onOpen={setImportOpen} versions={data.versions} instances={data.instances} onImport={async (input) => { await api.importInstance(input); await refresh(); setToast({ text: `备份已恢复为“${input.name}”，请启动实例验证` }); }} />    <AnimatePresence>{toast && <motion.div className={`toast ${toast.error ? 'error' : ''}`} initial={{ opacity: 0, y: 12, scale: .98 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 8 }}>{toast.error ? <WarningCircle size={19} /> : <CheckCircle size={19} />}<span>{toast.text}</span></motion.div>}</AnimatePresence>
  </div>;
}
