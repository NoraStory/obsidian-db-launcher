import { MagnifyingGlass, Plus } from '@phosphor-icons/react';
import { listen } from '@tauri-apps/api/event';
import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { Catalog } from './components/Catalog';
import { CommandPalette } from './components/CommandPalette';
import { CreateDialog } from './components/CreateDialog';
import { Dashboard } from './components/Dashboard';
import { Downloads } from './components/Downloads';
import { ImportDialog } from './components/ImportDialog';
import { InstanceDetail } from './components/instance/InstanceDetail';
import { Instances } from './components/Instances';
import { NotificationCenter } from './components/NotificationCenter';
import { Settings } from './components/Settings';
import { Sidebar } from './components/Sidebar';
import { UninstallScreen } from './components/UninstallScreen';
import { Button, GlassSurface, Magnetic, ToastLayer } from './components/ui';
import type { ToastMessage } from './components/ui';
import { api, isDesktop, onDashboardChanged } from './lib/api';
import type { AppSettings, DashboardData, InstanceTab, Page } from './types';
import './styles/index.css';

const emptyData: DashboardData = {
  instances: [],
  versions: [],
  downloads: [],
  settings: { dataRoot: '', downloadSource: 'auto', autoStart: false, minimizeToTray: true, reducedEffects: false },
  dataRootBytes: 0,
};

const TITLES: Record<Page, string> = {
  overview: '工作台',
  instances: '数据库实例',
  catalog: '数据库目录',
  downloads: '下载任务',
  settings: '设置',
};

export default function App() {
  const [data, setData] = useState<DashboardData>(emptyData);
  const [loading, setLoading] = useState(true);
  const [connected, setConnected] = useState(true);
  const [page, setPage] = useState<Page>('overview');
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [initialVersion, setInitialVersion] = useState<string>();
  const [detail, setDetail] = useState<{ id: string; tab?: InstanceTab }>();
  const [toast, setToast] = useState<ToastMessage>();
  const [mode, setMode] = useState<'normal' | 'uninstall' | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const [scrollProgress, setScrollProgress] = useState(0);

  const notify = useCallback((text: string, error = false) => setToast({ text, error }), []);

  const refresh = useCallback(async () => {
    try {
      setData(await api.dashboard());
      setConnected(true);
    } catch {
      setConnected(false);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    refresh();
    return onDashboardChanged(refresh);
  }, [refresh]);

  useEffect(() => {
    api
      .startupMode()
      .then((next) => setMode(next))
      .catch(() => setMode('normal'));
  }, []);

  useEffect(() => {
    if (!isDesktop) return;
    let disposed = false;
    let unlisten = () => {};
    listen('show-uninstall', () => setMode('uninstall')).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten();
    };
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(undefined), 3200);
    return () => clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    const element = scrollRef.current;
    if (!element) return;
    const onScroll = () => {
      const max = element.scrollHeight - element.clientHeight;
      setScrollProgress(max > 8 ? Math.min(1, element.scrollTop / max) : 0);
    };
    element.addEventListener('scroll', onScroll, { passive: true });
    onScroll();
    return () => element.removeEventListener('scroll', onScroll);
  }, [loading]);

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: 0 });
    setScrollProgress(0);
  }, [page]);

  useEffect(() => {
    function handler(event: KeyboardEvent) {
      if (!(event.ctrlKey || event.metaKey)) return;
      const key = event.key.toLowerCase();
      if (key === 'n') {
        event.preventDefault();
        openCreate();
      } else if (key === 'k') {
        event.preventDefault();
        setPaletteOpen(true);
      }
    }
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, []);

  function openCreate(versionId?: string) {
    setInitialVersion(versionId);
    setCreateOpen(true);
  }

  async function startInstance(id: string) {
    await api.start(id);
    await refresh();
  }

  async function stopInstance(id: string) {
    await api.stop(id);
    await refresh();
  }

  async function deleteInstance(id: string) {
    await api.remove(id);
    await refresh();
  }

  async function stopAllInstances() {
    await api.stopAll();
    await refresh();
  }

  async function startAllInstances() {
    const ids = data.instances.filter((instance) => instance.status !== 'running').map((instance) => instance.id);
    if (ids.length === 0) {
      notify('所有实例都已在运行');
      return;
    }
    const results = await Promise.allSettled(ids.map((id) => api.start(id)));
    await refresh();
    const failed = results.filter((result) => result.status === 'rejected').length;
    notify(failed === 0 ? `${ids.length} 个实例已启动` : `${ids.length - failed} 个实例已启动，${failed} 个失败`, failed > 0);
  }

  async function act(callback: () => Promise<unknown>, message: string) {
    try {
      await callback();
      await refresh();
      notify(message);
      return true;
    } catch (error) {
      notify(String(error), true);
      return false;
    }
  }

  const running = data.instances.filter((instance) => instance.status === 'running').length;
  const activeDownloads = data.downloads.filter((task) =>
    ['queued', 'downloading', 'verifying', 'paused'].includes(task.status),
  ).length;
  const selected = data.instances.find((instance) => instance.id === detail?.id);

  if (mode === null) {
    return (
      <div className="boot-screen">
        <span className="spinner" />
      </div>
    );
  }

  if (mode === 'uninstall') {
    return (
      <MotionConfig reducedMotion="user">
        <UninstallScreen />
      </MotionConfig>
    );
  }

  return (
    <MotionConfig reducedMotion={data.settings.reducedEffects ? 'always' : 'user'}>
    <div className={`app-shell ${data.settings.reducedEffects ? 'reduced-effects' : ''}`}>
      <div className="scene" aria-hidden="true">
        <div className="scene-deep" />
        <div className="scene-glow" />
        <div className="scene-grid" />
      </div>
      <Sidebar
        page={page}
        onPage={setPage}
        onCreate={() => openCreate()}
        running={running}
        activeDownloads={activeDownloads}
      />

      <main className="main-shell">
        <header className="topbar">
          <div className="breadcrumb">
            <span>本地工作区</span>
            <i>/</i>
            <strong>{TITLES[page]}</strong>
          </div>
          <div className="topbar-actions">
            <button className="search-trigger" onClick={() => setPaletteOpen(true)} aria-label="打开命令面板">
              <GlassSurface radius={999} bezel={10} blur={10} variant="tint" />
              <MagnifyingGlass size={16} weight="light" />
              <span style={{ flex: 1, textAlign: 'left', fontSize: 13 }}>快速查找</span>
              <span className="kbd">Ctrl K</span>
            </button>
            <NotificationCenter
              instances={data.instances}
              downloads={data.downloads}
              onOpenInstance={(id, tab) => setDetail({ id, tab })}
              onRetryDownload={(id) => {
                act(() => api.resumeDownload(id), '已从断点继续下载');
              }}
              onOpenDownloads={() => setPage('downloads')}
            />
            <Magnetic>
              <Button variant="primary" icon={<Plus size={15} />} onClick={() => openCreate()}>
                新建实例
              </Button>
            </Magnetic>
          </div>
        </header>

        <div className="scroll-progress" aria-hidden="true">
          <i style={{ transform: `scaleX(${scrollProgress})`, opacity: scrollProgress > 0.01 ? 1 : 0 }} />
        </div>

        <div className="page-scroll" ref={scrollRef}>
          {loading ? (
            <div className="loading-state">
              <span className="spinner" />
              <p>正在连接本地引擎…</p>
            </div>
          ) : (
            <AnimatePresence mode="wait" initial={false}>
              <motion.div
                key={page}
                initial={{ opacity: 0, clipPath: 'inset(0 100% 0 0)' }}
                animate={{ opacity: 1, clipPath: 'inset(0 0% 0 0)' }}
                exit={{ opacity: 0, clipPath: 'inset(0 0 0 100%)' }}
                transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
              >
                {page === 'overview' ? (
                  <Dashboard
                    instances={data.instances}
                    dataRoot={data.settings.dataRoot}
                    dataRootBytes={data.dataRootBytes}
                    onCreate={() => openCreate()}
                    onStop={(id) => { stopInstance(id).catch((error) => notify(String(error), true)); }}
                    onSelect={(id) => setDetail({ id })}
                    onCatalog={() => setPage('catalog')}
                    onOpenInstances={() => setPage('instances')}
                  />
                ) : null}
                {page === 'instances' ? (
                  <Instances
                    instances={data.instances}
                    onSelect={(id) => setDetail({ id })}
                    onCreate={() => openCreate()}
                    onStart={startInstance}
                    onStop={stopInstance}
                    onDelete={deleteInstance}
                    onStartAll={() => { startAllInstances().catch((error) => notify(String(error), true)); }}
                    onStopAll={stopAllInstances}
                    onToast={notify}
                  />
                ) : null}
                {page === 'catalog' ? (
                  <Catalog
                    versions={data.versions}
                    onInstall={(id) => { act(() => api.install(id), '下载任务已开始'); }}
                    onCreate={(id) => openCreate(id)}
                    onUninstall={(id) => { act(() => api.uninstallRuntime(id), '共享运行时已卸载'); }}
                  />
                ) : null}
                {page === 'downloads' ? (
                  <Downloads
                    tasks={data.downloads}
                    onCancel={(id) => { act(() => api.cancelDownload(id), '下载已取消'); }}
                    onPause={(id) => { act(() => api.pauseDownload(id), '下载已暂停'); }}
                    onResume={(id) => { act(() => api.resumeDownload(id), '已从断点继续下载'); }}
                  />
                ) : null}
                {page === 'settings' ? (
                  <Settings
                    settings={data.settings}
                    onImport={() => setImportOpen(true)}
                    onSave={async (settings: AppSettings) => {
                      try {
                        await api.saveSettings(settings);
                        await refresh();
                        notify('设置已保存');
                        return true;
                      } catch (error) {
                        notify(String(error), true);
                        return false;
                      }
                    }}
                  />
                ) : null}
              </motion.div>
            </AnimatePresence>
          )}
        </div>

        <footer className="statusbar">
          <div className="status-group">
            <span className={`dot ${connected ? '' : 'off'}`} />
            <span>{connected ? '本地引擎已连接' : '本地引擎连接中断'}</span>
            <span className="status-sep" />
            <span>{running} 个服务运行中</span>
            <span className="status-sep" />
            <span title={data.settings.dataRoot}>{data.settings.dataRoot || '—'}</span>
          </div>
          <div className="status-group">
            <span>127.0.0.1</span>
            <span className="status-sep" />
            <span>{isDesktop ? 'TAURI / WINDOWS' : 'UI PREVIEW'}</span>
          </div>
        </footer>
      </main>

      <CreateDialog
        open={createOpen}
        versions={data.versions}
        instances={data.instances}
        initialVersion={initialVersion}
        onOpen={setCreateOpen}
        onCreate={async (input) => {
          await api.create(input);
          await refresh();
          notify(`实例「${input.name}」已创建`);
        }}
      />

      <InstanceDetail
        instance={selected}
        initialTab={detail?.tab}
        onClose={() => setDetail(undefined)}
        onStart={(id) => { startInstance(id).catch((error) => notify(String(error), true)); }}
        onStop={(id) => { stopInstance(id).catch((error) => notify(String(error), true)); }}
        onDelete={async (id) => {
          try {
            await api.remove(id);
            await refresh();
            setDetail(undefined);
            notify('实例已删除');
          } catch (error) {
            notify(String(error), true);
          }
        }}
        onPort={async (id, port) => {
          await api.changePort(id, port);
          await refresh();
        }}
        onPassword={async (id, oldPassword, newPassword) => {
          await api.changePassword(id, oldPassword, newPassword);
        }}
        onExport={async (id) => {
          try {
            const exported = await api.exportInstance(id);
            if (exported) notify('备份已导出，可迁移到其他 Windows 电脑');
            return exported;
          } catch (error) {
            notify(String(error), true);
            return false;
          }
        }}
      />

      <ImportDialog
        open={importOpen}
        onOpen={setImportOpen}
        versions={data.versions}
        instances={data.instances}
        onImport={async (input) => {
          await api.importInstance(input);
          await refresh();
          notify(`备份已恢复为「${input.name}」，请启动实例验证`);
        }}
      />

      <CommandPalette
        open={paletteOpen}
        onOpenChange={setPaletteOpen}
        instances={data.instances}
        onOpenInstance={(id) => setDetail({ id })}
        onNavigate={setPage}
        onCreate={() => openCreate()}
        onStopAll={() => { stopAllInstances().catch((error) => notify(String(error), true)); }}
        onImport={() => setImportOpen(true)}
      />

      <ToastLayer toast={toast} />
    </div>
    </MotionConfig>
  );
}
