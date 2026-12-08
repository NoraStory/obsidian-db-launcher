import {
  ArrowRight,
  DownloadSimple,
  FolderOpen,
  GearSix,
  GridFour,
  MagnifyingGlass,
  Plus,
  Stack,
  Stop,
  UploadSimple,
} from '@phosphor-icons/react';
import * as RadixDialog from '@radix-ui/react-dialog';
import { useEffect, useMemo, useState } from 'react';
import type { DbInstance, Page } from '../types';
import { DB_META } from '../types';
import { GlassSurface } from './ui';

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  instances: DbInstance[];
  onOpenInstance: (id: string) => void;
  onNavigate: (page: Page) => void;
  onCreate: () => void;
  onStopAll: () => void;
  onImport: () => void;
}

interface Item {
  id: string;
  label: string;
  hint?: string;
  icon: React.ReactNode;
  run: () => void;
}

const PAGES: { page: Page; label: string; icon: React.ReactNode }[] = [
  { page: 'overview', label: '工作台', icon: <GridFour size={15} weight="light" /> },
  { page: 'instances', label: '数据库实例', icon: <FolderOpen size={15} weight="light" /> },
  { page: 'catalog', label: '数据库目录', icon: <Stack size={15} weight="light" /> },
  { page: 'downloads', label: '下载任务', icon: <DownloadSimple size={15} weight="light" /> },
  { page: 'settings', label: '设置', icon: <GearSix size={15} weight="light" /> },
];

export function CommandPalette({
  open,
  onOpenChange,
  instances,
  onOpenInstance,
  onNavigate,
  onCreate,
  onStopAll,
  onImport,
}: Props) {
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);

  useEffect(() => {
    if (open) {
      setQuery('');
      setActive(0);
    }
  }, [open]);

  const groups = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    const match = (text: string) => text.toLowerCase().includes(keyword);
    const instanceItems: Item[] = instances
      .filter((instance) => match(`${instance.name} ${DB_META[instance.kind].name} ${instance.port} ${instance.status}`))
      .map((instance) => ({
        id: `instance:${instance.id}`,
        label: instance.name,
        hint: `${DB_META[instance.kind].name} · :${instance.port}`,
        icon: <span className="db-badge" style={{ '--db-color': DB_META[instance.kind].color } as React.CSSProperties}>{DB_META[instance.kind].short}</span>,
        run: () => onOpenInstance(instance.id),
      }));
    const pageItems: Item[] = PAGES.filter((entry) => match(entry.label)).map((entry) => ({
      id: `page:${entry.page}`,
      label: entry.label,
      icon: entry.icon,
      run: () => onNavigate(entry.page),
    }));
    const actions: Item[] = [
      { id: 'action:create', label: '新建数据库实例', hint: 'Ctrl N', icon: <Plus size={15} />, run: onCreate },
      { id: 'action:stop-all', label: '停止全部实例', icon: <Stop size={15} />, run: onStopAll },
      { id: 'action:import', label: '导入备份', icon: <UploadSimple size={15} />, run: onImport },
    ].filter((item) => match(item.label));

    return [
      { label: '实例', items: instanceItems },
      { label: '页面', items: pageItems },
      { label: '操作', items: actions },
    ].filter((group) => group.items.length > 0);
  }, [query, instances, onOpenInstance, onNavigate, onCreate, onStopAll, onImport]);

  const flat = useMemo(() => groups.flatMap((group) => group.items), [groups]);

  useEffect(() => {
    if (active >= flat.length) setActive(0);
  }, [flat.length, active]);

  function execute(item?: Item) {
    if (!item) return;
    onOpenChange(false);
    item.run();
  }

  function onKeyDown(event: React.KeyboardEvent) {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      setActive((index) => (flat.length ? (index + 1) % flat.length : 0));
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      setActive((index) => (flat.length ? (index - 1 + flat.length) % flat.length : 0));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      execute(flat[active]);
    }
  }

  let offset = 0;

  return (
    <RadixDialog.Root open={open} onOpenChange={onOpenChange}>
      {open ? (
        <RadixDialog.Portal>
          <RadixDialog.Overlay className="overlay" />
          <RadixDialog.Content className="palette" aria-describedby={undefined} onKeyDown={onKeyDown}>
            <RadixDialog.Title className="sr-only">命令面板</RadixDialog.Title>
            <GlassSurface radius={28} bezel={18} blur={12} variant="tint" />
            <div className="palette-input">
              <MagnifyingGlass size={17} weight="light" />
              <input
                autoFocus
                value={query}
                onChange={(event) => {
                  setQuery(event.target.value);
                  setActive(0);
                }}
                placeholder="搜索实例、页面或操作…"
                aria-label="搜索实例、页面或操作"
              />
              <span className="kbd">Esc</span>
            </div>
            <div className="palette-list" role="listbox" aria-label="命令结果">
              {flat.length === 0 ? (
                <p className="palette-empty">没有匹配的结果</p>
              ) : (
                groups.map((group) => {
                  const start = offset;
                  offset += group.items.length;
                  return (
                    <div key={group.label}>
                      <p className="palette-label">{group.label}</p>
                      {group.items.map((item, index) => {
                        const itemIndex = start + index;
                        return (
                          <button
                            key={item.id}
                            className="palette-item"
                            role="option"
                            aria-selected={itemIndex === active}
                            data-active={itemIndex === active}
                            onMouseEnter={() => setActive(itemIndex)}
                            onClick={() => execute(item)}
                          >
                            {item.icon}
                            <span>{item.label}</span>
                            {item.hint ? <small>{item.hint}</small> : <ArrowRight size={13} />}
                          </button>
                        );
                      })}
                    </div>
                  );
                })
              )}
            </div>
          </RadixDialog.Content>
        </RadixDialog.Portal>
      ) : null}
    </RadixDialog.Root>
  );
}
