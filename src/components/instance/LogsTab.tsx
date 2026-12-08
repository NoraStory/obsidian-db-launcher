import * as Switch from '@radix-ui/react-switch';
import { ArrowsClockwise, DownloadSimple } from '@phosphor-icons/react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../../lib/api';
import type { DbInstance, LogSource } from '../../types';
import { Button, Segmented } from '../ui';

export function LogsTab({ instance }: { instance: DbInstance }) {
  const [source, setSource] = useState<LogSource>('server');
  const [auto, setAuto] = useState(true);
  const [filter, setFilter] = useState('');
  const [content, setContent] = useState('');
  const [error, setError] = useState('');
  const preRef = useRef<HTMLPreElement>(null);

  const load = useCallback(async () => {
    try {
      const tail = await api.logTail(instance.id, source);
      setContent(tail.content);
      setError('');
    } catch (reason) {
      setError(String(reason));
    }
  }, [instance.id, source]);

  useEffect(() => {
    setContent('');
    load();
  }, [load]);

  useEffect(() => {
    if (!auto) return;
    const timer = setInterval(load, 1500);
    return () => clearInterval(timer);
  }, [auto, load]);

  useEffect(() => {
    if (auto && preRef.current) {
      preRef.current.scrollTop = preRef.current.scrollHeight;
    }
  }, [content, auto]);

  const lines = content.split('\n');
  const visible = filter
    ? lines.filter((line) => line.toLowerCase().includes(filter.toLowerCase())).join('\n')
    : content;

  return (
    <div>
      <div className="log-toolbar">
        <div className="toolbar-group">
          <Segmented
            ariaLabel="日志来源"
            value={source}
            onChange={setSource}
            options={[
              { value: 'server', label: '数据库输出' },
              { value: 'launcher', label: '启动器输出' },
            ]}
          />
          <label className="search-input" style={{ minWidth: 160 }}>
            <input
              value={filter}
              onChange={(event) => setFilter(event.target.value)}
              placeholder="过滤关键字…"
              aria-label="过滤日志关键字"
            />
          </label>
        </div>
        <div className="toolbar-group">
          <label style={{ display: 'flex', alignItems: 'center', gap: 7, fontSize: 11.5, color: 'var(--text-3)' }}>
            自动刷新
            <Switch.Root checked={auto} onCheckedChange={setAuto} className="switch">
              <Switch.Thumb className="switch-thumb" />
            </Switch.Root>
          </label>
          <Button size="sm" variant="ghost" icon={<ArrowsClockwise size={14} />} onClick={load}>刷新</Button>
          <Button size="sm" variant="ghost" icon={<DownloadSimple size={14} />} onClick={() => api.exportDiagnostics(instance.id)}>
            导出诊断
          </Button>
        </div>
      </div>

      {error ? <p className="error-text" style={{ marginBottom: 8 }}>{error}</p> : null}
      <pre className="log-view" ref={preRef}>{visible || '暂无日志输出'}</pre>
      <p className="muted" style={{ fontSize: 11, marginTop: 8 }}>
        仅显示文件末尾 64KB，并按关键字脱敏。共 {lines.length} 行。
      </p>
    </div>
  );
}
