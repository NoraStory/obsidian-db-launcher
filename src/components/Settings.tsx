import { FolderOpen, HardDrives, ShieldCheck, Trash, UploadSimple } from '@phosphor-icons/react';
import * as Switch from '@radix-ui/react-switch';
import { useEffect, useState } from 'react';
import { api } from '../lib/api';
import type { AppSettings } from '../types';
import { Button, Dialog, DialogTitle, Field, PageHeader } from './ui';
import { UninstallPanel } from './UninstallPanel';

interface Props {
  settings: AppSettings;
  onSave: (settings: AppSettings) => Promise<boolean>;
  onImport: () => void;
}

export function Settings({ settings, onSave, onImport }: Props) {
  const [draft, setDraft] = useState(settings);
  const [saved, setSaved] = useState(false);
  const [uninstallOpen, setUninstallOpen] = useState(false);
  const [canUninstall, setCanUninstall] = useState(false);

  useEffect(() => setDraft(settings), [settings]);

  useEffect(() => {
    let disposed = false;
    api
      .uninstallInfo()
      .then(() => {
        if (!disposed) setCanUninstall(true);
      })
      .catch(() => {
        if (!disposed) setCanUninstall(false);
      });
    return () => {
      disposed = true;
    };
  }, []);

  async function save() {
    const ok = await onSave(draft);
    if (!ok) return;
    setSaved(true);
    setTimeout(() => setSaved(false), 1600);
  }

  return (
    <div className="page">
      <PageHeader
        eyebrow="工作区首选项"
        title="设置"
        description="管理数据根目录、备份迁移与应用行为。"
      />

      <div className="settings-layout">
        <div className="settings-main">
          <section className="section">
            <div className="section-head">
              <HardDrives size={18} weight="light" />
              <div>
                <h2>数据存储</h2>
                <p>数据库运行时、实例数据与缓存的统一根目录</p>
              </div>
            </div>
            <div className="section-body">
              <Field
                label="数据根目录"
                hint="切换目录仅在没有任何实例时允许；WebView2 与 Windows 凭据仍使用系统目录。"
              >
                <div style={{ display: 'flex', gap: 8 }}>
                  <input
                    className="input"
                    value={draft.dataRoot}
                    onChange={(event) => setDraft({ ...draft, dataRoot: event.target.value })}
                  />
                  <Button
                    variant="secondary"
                    icon={<FolderOpen size={15} />}
                    onClick={async () => {
                      const path = await api.chooseDataRoot();
                      if (path) setDraft({ ...draft, dataRoot: path });
                    }}
                  >
                    浏览
                  </Button>
                </div>
              </Field>
            </div>
          </section>

          <section className="section">
            <div className="section-head">
              <UploadSimple size={18} weight="light" />
              <div>
                <h2>备份与迁移</h2>
                <p>从备份包恢复数据库，不会覆盖已有实例</p>
              </div>
            </div>
            <div className="section-body">
              <p className="muted" style={{ fontSize: 12, lineHeight: 1.7 }}>
                移动到新电脑或新的数据目录时，先停止并导出原实例，再在这里恢复。对应版本的数据库运行时需要提前安装。
              </p>
              <div style={{ display: 'flex', gap: 8 }}>
                <Button variant="secondary" icon={<UploadSimple size={15} />} onClick={onImport}>
                  导入备份
                </Button>
              </div>
              <p className="muted" style={{ fontSize: 11.5 }}>
                备份包包含数据文件与 SHA-256 清单，不包含明文密码、运行日志或诊断信息。
              </p>
            </div>
          </section>

          <section className="section">
            <div className="section-head">
              <ShieldCheck size={18} weight="light" />
              <div>
                <h2>下载与行为</h2>
                <p>运行时只从官方源下载，并通过发布方 SHA-256 校验</p>
              </div>
            </div>
            <div className="section-body">
              <SwitchRow
                label="关闭窗口时最小化到托盘"
                description="数据库继续运行，可从托盘真正退出"
                checked={draft.minimizeToTray}
                onChange={(checked) => setDraft({ ...draft, minimizeToTray: checked })}
              />
              <SwitchRow
                label="启动器打开时恢复运行实例"
                description="仅恢复上次由启动器管理且正常运行的实例"
                checked={draft.autoStart}
                onChange={(checked) => setDraft({ ...draft, autoStart: checked })}
              />
              <SwitchRow
                label="减少视觉特效"
                description="关闭界面动效与过渡动画"
                checked={draft.reducedEffects}
                onChange={(checked) => setDraft({ ...draft, reducedEffects: checked })}
              />
            </div>
          </section>

          {canUninstall ? (
            <section className="section danger-section">
              <div className="section-head">
                <Trash size={18} weight="light" />
                <div>
                  <h2>卸载应用</h2>
                  <p>移除应用文件、快捷方式与卸载注册项</p>
                </div>
              </div>
              <div className="section-body">
                <p className="muted" style={{ fontSize: 12, lineHeight: 1.7 }}>
                  卸载时可以保留数据库数据，或连同数据目录一起删除。安装目录中也会生成 Uninstall.exe，可从 Windows 应用列表或开始菜单直接卸载。
                </p>
                <div style={{ display: 'flex', gap: 8 }}>
                  <Button variant="danger" icon={<Trash size={15} />} onClick={() => setUninstallOpen(true)}>
                    卸载 Obsidian DB
                  </Button>
                </div>
              </div>
            </section>
          ) : null}

          <div>
            <Button variant="primary" onClick={save}>
              {saved ? '设置已保存' : '保存设置'}
            </Button>
          </div>
        </div>

        <aside className="settings-aside">
          <span className="eyebrow">OBSIDIAN DB</span>
          <h3>本地优先，<br />默认安全。</h3>
          <p>数据库不注册系统服务，不开放外部网络。每个实例都拥有独立目录与端口，密码保存在 Windows 凭据保管库。</p>
          <small>当前版本 0.1.0</small>
        </aside>
      </div>

      <Dialog open={uninstallOpen} onOpenChange={setUninstallOpen}>
        <DialogTitle className="sr-only">卸载 Obsidian DB</DialogTitle>
        <div className="dialog-body">
          <UninstallPanel onCancel={() => setUninstallOpen(false)} />
        </div>
      </Dialog>
    </div>
  );
}

function SwitchRow({
  label,
  description,
  checked,
  onChange,
}: {
  label: string;
  description: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className="switch-row">
      <div>
        <strong>{label}</strong>
        <p>{description}</p>
      </div>
      <Switch.Root checked={checked} onCheckedChange={onChange} className="switch">
        <Switch.Thumb className="switch-thumb" />
      </Switch.Root>
    </div>
  );
}
