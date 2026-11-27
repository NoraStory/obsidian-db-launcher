import * as Switch from '@radix-ui/react-switch';
import { FolderOpen, HardDrives, ShieldCheck } from '@phosphor-icons/react';
import { useEffect, useState } from 'react';
import { api } from '../lib/api';
import type { AppSettings } from '../types';

export function Settings({ settings, onSave }: { settings: AppSettings; onSave: (settings: AppSettings) => Promise<void> }) {
  const [draft, setDraft] = useState(settings);
  const [saved, setSaved] = useState(false);
  useEffect(() => setDraft(settings), [settings]);
  async function save() { await onSave(draft); setSaved(true); setTimeout(() => setSaved(false), 1600); }
  return <div className="page settings-page"><section className="page-title"><div><p className="eyebrow"><span />工作区首选项</p><h1>设置</h1><p>管理存储位置、下载渠道与应用行为。</p></div></section><div className="settings-layout"><div className="settings-sections">
    <section className="settings-section"><div className="settings-section-title"><HardDrives size={20} weight="light" /><div><h2>数据存储</h2><p>数据库程序、实例数据与缓存的统一根目录</p></div></div><label className="setting-field">数据根目录<div className="path-input"><input value={draft.dataRoot} onChange={(e) => setDraft({ ...draft, dataRoot: e.target.value })} /><button onClick={async () => { const path = await api.chooseDataRoot(); if (path) setDraft({ ...draft, dataRoot: path }); }}><FolderOpen size={16} />浏览</button></div><small>WebView2、Windows 凭据与启动器安装信息仍使用系统目录。</small></label></section>
    <section className="settings-section"><div className="settings-section-title"><ShieldCheck size={20} weight="light" /><div><h2>下载与行为</h2><p>所有镜像文件仍须通过官方 SHA-256 校验</p></div></div><label className="setting-field">默认下载渠道<select value={draft.downloadSource} onChange={(e) => setDraft({ ...draft, downloadSource: e.target.value as AppSettings['downloadSource'] })}><option value="auto">自动选择</option><option value="official">官方源优先</option><option value="mirror">镜像源优先</option></select><small>当前 Windows 原生包仅启用已核验官方源；镜像优先仅用于 Redis 的 WSL APT 软件源。</small></label><SettingSwitch label="关闭窗口时最小化到托盘" description="数据库继续运行，可从托盘真正退出" checked={draft.minimizeToTray} onChange={(checked) => setDraft({ ...draft, minimizeToTray: checked })} /><SettingSwitch label="启动器打开时恢复运行实例" description="仅恢复上次由启动器管理且正常运行的实例" checked={draft.autoStart} onChange={(checked) => setDraft({ ...draft, autoStart: checked })} /><SettingSwitch label="减少视觉特效" description="关闭环境光、材质模糊和界面动效" checked={draft.reducedEffects} onChange={(checked) => setDraft({ ...draft, reducedEffects: checked })} /></section>
    <button className="button-primary save-settings" onClick={save}>{saved ? '设置已保存' : '保存设置'}</button>
  </div><aside className="settings-info"><span>OBSIDIAN DB</span><h3>本地优先，<br />默认安全。</h3><p>数据库不注册系统服务，不开放外部网络。每个实例都拥有独立目录与端口。</p><div><i />当前版本 0.1.0</div></aside></div></div>;
}

function SettingSwitch({ label, description, checked, onChange }: { label: string; description: string; checked: boolean; onChange: (checked: boolean) => void }) {
  return <div className="setting-switch"><div><strong>{label}</strong><p>{description}</p></div><Switch.Root checked={checked} onCheckedChange={onChange} className="switch-root"><Switch.Thumb className="switch-thumb" /></Switch.Root></div>;
}
