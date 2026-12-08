import * as Tabs from '@radix-ui/react-tabs';
import { X } from '@phosphor-icons/react';
import { motion } from 'motion/react';
import { useEffect, useState } from 'react';
import { DB_META } from '../../types';
import type { DbInstance, InstanceTab } from '../../types';
import { Dialog, DialogClose, DialogTitle, StatusPill } from '../ui';
import { ConnectionTab } from './ConnectionTab';
import { ConsoleTab } from './ConsoleTab';
import { LogsTab } from './LogsTab';
import { OverviewTab } from './OverviewTab';
import { SettingsTab } from './SettingsTab';

interface Props {
  instance?: DbInstance;
  initialTab?: InstanceTab;
  onClose: () => void;
  onStart: (id: string) => void;
  onStop: (id: string) => void;
  onDelete: (id: string) => void;
  onPort: (id: string, port: number) => Promise<void>;
  onPassword: (id: string, oldPassword: string, newPassword: string) => Promise<void>;
  onExport: (id: string) => Promise<boolean>;
}

const TABS: { value: InstanceTab; label: string }[] = [
  { value: 'overview', label: '概览' },
  { value: 'connection', label: '连接' },
  { value: 'logs', label: '日志' },
  { value: 'console', label: '查询台' },
  { value: 'settings', label: '设置' },
];

export function InstanceDetail({
  instance,
  initialTab,
  onClose,
  onStart,
  onStop,
  onDelete,
  onPort,
  onPassword,
  onExport,
}: Props) {
  const [tab, setTab] = useState<InstanceTab>('overview');

  useEffect(() => {
    if (instance) setTab(initialTab ?? 'overview');
  }, [instance?.id, initialTab]);

  const meta = instance ? DB_META[instance.kind] : undefined;

  return (
    <Dialog open={Boolean(instance)} onOpenChange={(open) => { if (!open) onClose(); }} className="dialog--wide">
      {instance && meta ? (
        <>
          <div className="detail-head">
            <span className="db-badge" style={{ '--db-color': meta.color } as React.CSSProperties}>{meta.short}</span>
            <div className="detail-head-copy">
              <DialogTitle asChild>
                <h2>{instance.name}</h2>
              </DialogTitle>
              <p>
                {meta.name} · {instance.version}
                <StatusPill status={instance.status} />
              </p>
            </div>
            <DialogClose asChild>
              <button className="icon-btn" aria-label="关闭"><X size={18} /></button>
            </DialogClose>
          </div>

          <Tabs.Root value={tab} onValueChange={(value) => setTab(value as InstanceTab)} className="detail-tabs">
            <Tabs.List className="tabs-list">
              {TABS.map((item) => (
                <Tabs.Trigger key={item.value} value={item.value} className="tab-trigger">
                  {item.label}
                  {tab === item.value ? (
                    <motion.span
                      layoutId="detail-tab-underline"
                      className="tab-underline"
                      transition={{ type: 'spring', stiffness: 480, damping: 38 }}
                    />
                  ) : null}
                </Tabs.Trigger>
              ))}
            </Tabs.List>

            <Tabs.Content value="overview" className="tab-panel">
              <OverviewTab
                instance={instance}
                onStart={onStart}
                onStop={onStop}
                onDelete={onDelete}
                onExport={onExport}
                onOpenConnection={() => setTab('connection')}
                onOpenLogs={() => setTab('logs')}
              />
            </Tabs.Content>
            <Tabs.Content value="connection" className="tab-panel">
              <ConnectionTab instance={instance} />
            </Tabs.Content>
            <Tabs.Content value="logs" className="tab-panel">
              <LogsTab instance={instance} />
            </Tabs.Content>
            <Tabs.Content value="console" className="tab-panel">
              <ConsoleTab instance={instance} />
            </Tabs.Content>
            <Tabs.Content value="settings" className="tab-panel">
              <SettingsTab instance={instance} onPort={onPort} onPassword={onPassword} />
            </Tabs.Content>
          </Tabs.Root>
        </>
      ) : null}
    </Dialog>
  );
}
