import { Play } from '@phosphor-icons/react';
import { useMemo, useState } from 'react';
import { api } from '../../lib/api';
import type { DatabaseKind, DbInstance, QueryResult } from '../../types';
import { Button } from '../ui';

const DEFAULT_SQL: Record<DatabaseKind, string> = {
  mysql: 'SELECT VERSION();',
  postgres: 'SELECT version();',
  redis: 'PING',
  mongodb: '',
};

function readHistory(key: string): string[] {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as string[]) : [];
  } catch {
    return [];
  }
}

export function ConsoleTab({ instance }: { instance: DbInstance }) {
  const storageKey = `obsidian.console.${instance.id}`;
  const [sql, setSql] = useState(DEFAULT_SQL[instance.kind]);
  const [history, setHistory] = useState<string[]>(() => readHistory(storageKey));
  const [result, setResult] = useState<QueryResult | null>(null);
  const [error, setError] = useState('');
  const [running, setRunning] = useState(false);

  const unavailable = instance.kind === 'mongodb' || instance.status !== 'running';
  const hint = useMemo(() => {
    if (instance.kind === 'mongodb') return 'MongoDB 暂不支持命令控制台，请在连接页复制连接串后使用 mongosh 或 Compass。';
    if (instance.status !== 'running') return '实例启动后才能执行查询。';
    return instance.kind === 'redis' ? '输入 Redis 命令，例如 GET key 或 INFO。' : '输入一条 SQL 语句，Ctrl + Enter 执行。';
  }, [instance.kind, instance.status]);

  async function execute() {
    if (unavailable || running || !sql.trim()) return;
    setRunning(true);
    setError('');
    try {
      const next = await api.runConsole(instance.id, sql);
      setResult(next);
      const trimmed = sql.trim();
      const merged = [trimmed, ...history.filter((item) => item !== trimmed)].slice(0, 20);
      setHistory(merged);
      try {
        localStorage.setItem(storageKey, JSON.stringify(merged));
      } catch {
        // 忽略本地存储失败
      }
    } catch (reason) {
      setResult(null);
      setError(String(reason));
    } finally {
      setRunning(false);
    }
  }

  return (
    <div>
      <div className="console-toolbar">
        <span>{hint}</span>
        <span className="mono">127.0.0.1:{instance.port}</span>
      </div>

      <div className="console-editor">
        <textarea
          className="textarea"
          value={sql}
          onChange={(event) => setSql(event.target.value)}
          onKeyDown={(event) => {
            if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
              event.preventDefault();
              execute();
            }
          }}
          placeholder={instance.kind === 'redis' ? 'PING' : 'SELECT 1;'}
          spellCheck={false}
          disabled={instance.kind === 'mongodb'}
          aria-label="查询输入"
        />
        <Button
          className="console-run"
          size="sm"
          variant="primary"
          loading={running}
          disabled={unavailable || !sql.trim()}
          icon={<Play size={13} />}
          onClick={execute}
        >
          执行
        </Button>
      </div>

      {history.length > 0 ? (
        <div className="console-history">
          {history.slice(0, 8).map((item) => (
            <button key={item} onClick={() => setSql(item)} title={item}>{item}</button>
          ))}
        </div>
      ) : null}

      <div className="console-result">
        {error ? <p className="error-text">{error}</p> : null}
        {!error && result ? (
          result.kind === 'table' ? (
            <>
              <div className="console-status">
                <span>
                  {result.rows.length} 行 · {result.elapsedMs} ms
                  {result.truncated ? ' · 结果已截断' : ''}
                </span>
                <span>{result.columns.length} 列</span>
              </div>
              <div className="console-table-wrap">
                <table className="result-table">
                  <thead>
                    <tr>
                      {result.columns.map((column, index) => (
                        <th key={`${column}-${index}`}>{column}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {result.rows.map((row, rowIndex) => (
                      <tr key={rowIndex}>
                        {result.columns.map((_, cellIndex) => (
                          <td key={cellIndex} title={row[cellIndex] ?? ''}>{row[cellIndex] ?? ''}</td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          ) : (
            <div className="console-message">
              {result.message}
              <span className="muted"> · {result.elapsedMs} ms</span>
            </div>
          )
        ) : null}
        {!error && !result ? (
          <div className="console-message">执行结果会显示在这里。</div>
        ) : null}
      </div>
    </div>
  );
}
