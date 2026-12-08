import { Bell, DownloadSimple, WarningCircle } from '@phosphor-icons/react';
import * as Popover from '@radix-ui/react-popover';
import { motion } from 'motion/react';
import { useMemo, useState } from 'react';
import type { DbInstance, DownloadTask, InstanceTab } from '../types';
import { GlassSurface } from './ui';

interface Props {
  instances: DbInstance[];
  downloads: DownloadTask[];
  onOpenInstance: (id: string, tab: InstanceTab) => void;
  onRetryDownload: (id: string) => void;
  onOpenDownloads: () => void;
}

interface Notice {
  key: string;
  tone: 'error' | 'warning';
  title: string;
  detail: string;
  actions: { label: string; run: () => void }[];
}

const STORAGE_KEY = 'obsidian.dismissed-notices';

function readDismissed(): string[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? (JSON.parse(raw) as string[]) : [];
  } catch {
    return [];
  }
}

export function NotificationCenter({ instances, downloads, onOpenInstance, onRetryDownload, onOpenDownloads }: Props) {
  const [dismissed, setDismissed] = useState<string[]>(readDismissed);
  const [open, setOpen] = useState(false);

  const notices = useMemo<Notice[]>(() => {
    const list: Notice[] = [];
    for (const instance of instances) {
      if (instance.status === 'error') {
        list.push({
          key: `instance:${instance.id}`,
          tone: 'error',
          title: `实例异常：${instance.name}`,
          detail: instance.lastError || '数据库进程已退出，请查看运行日志',
          actions: [
            { label: '查看日志', run: () => onOpenInstance(instance.id, 'logs') },
            { label: '打开详情', run: () => onOpenInstance(instance.id, 'overview') },
          ],
        });
      }
    }
    for (const task of downloads) {
      if (task.status === 'failed') {
        list.push({
          key: `download:${task.id}`,
          tone: 'error',
          title: `下载失败：${task.name}`,
          detail: task.error || '下载未完成，可重试断点续传',
          actions: [
            { label: '重试下载', run: () => onRetryDownload(task.id) },
            { label: '查看任务', run: onOpenDownloads },
          ],
        });
      } else if (task.status === 'paused') {
        list.push({
          key: `download:${task.id}`,
          tone: 'warning',
          title: `下载已暂停：${task.name}`,
          detail: '可从断点继续下载',
          actions: [
            { label: '继续下载', run: () => onRetryDownload(task.id) },
            { label: '查看任务', run: onOpenDownloads },
          ],
        });
      }
    }
    return list.filter((notice) => !dismissed.includes(notice.key));
  }, [instances, downloads, dismissed, onOpenInstance, onOpenDownloads, onRetryDownload]);

  function dismiss(key: string) {
    const next = [...dismissed, key];
    setDismissed(next);
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next.slice(-100)));
    } catch {
      // 忽略本地存储失败
    }
  }

  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button className="icon-btn notif-trigger" aria-label={`通知中心，${notices.length} 项待处理`}>
          <GlassSurface radius={999} bezel={8} blur={8} variant="tint" />
          <Bell size={18} weight="light" />
          {notices.length > 0 ? (
            <motion.b
              key={notices.length}
              className="notif-count"
              initial={{ scale: 0.6, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              transition={{ type: 'spring', stiffness: 520, damping: 22 }}
            >
              {notices.length > 9 ? '9+' : notices.length}
            </motion.b>
          ) : null}
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="popover" sideOffset={8} align="end">
          <GlassSurface radius={28} bezel={16} blur={12} variant="tint" />
          <div className="popover-head">
            <span>通知中心</span>
            <span className="muted" style={{ fontSize: 11 }}>{notices.length} 项待处理</span>
          </div>
          {notices.length === 0 ? (
            <div className="palette-empty">暂无需要处理的事项</div>
          ) : (
            <div className="popover-list">
              {notices.map((notice) => (
                <div className="notice-item" key={notice.key}>
                  <span className={`notice-icon ${notice.tone}`}>
                    {notice.tone === 'error' ? <WarningCircle size={16} /> : <DownloadSimple size={16} />}
                  </span>
                  <div className="notice-body">
                    <strong>{notice.title}</strong>
                    <p>{notice.detail}</p>
                    <div className="notice-actions">
                      {notice.actions.map((action) => (
                        <button
                          key={action.label}
                          onClick={() => {
                            setOpen(false);
                            action.run();
                          }}
                        >
                          {action.label}
                        </button>
                      ))}
                      <button className="muted-action" onClick={() => dismiss(notice.key)}>
                        忽略
                      </button>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
