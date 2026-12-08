import { useVirtualizer } from '@tanstack/react-virtual';
import type { CSSProperties, ReactNode } from 'react';
import { useRef } from 'react';

export interface Column<T> {
  key: string;
  header: ReactNode;
  cell: (row: T, index: number) => ReactNode;
  align?: 'left' | 'right';
}

interface Props<T> {
  columns: Column<T>[];
  rows: T[];
  rowKey: (row: T) => string;
  template: string;
  rowHeight?: number;
  maxHeight?: number;
  virtualize?: boolean;
  onRowClick?: (row: T) => void;
  empty?: ReactNode;
  className?: string;
}

export function DataTable<T>({
  columns,
  rows,
  rowKey,
  template,
  rowHeight = 52,
  maxHeight,
  virtualize = false,
  onRowClick,
  empty,
  className = '',
}: Props<T>) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const useVirtual = virtualize && rows.length > 60;
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 8,
    enabled: useVirtual,
  });
  const gridStyle = { '--cols': template } as CSSProperties;

  return (
    <div className={`dtable ${className}`.trim()} role="table">
      <div className="dtable-head" role="row" style={gridStyle}>
        {columns.map((column) => (
          <div
            key={column.key}
            role="columnheader"
            className={`dtable-cell ${column.align === 'right' ? 'right' : ''}`}
          >
            {column.header}
          </div>
        ))}
      </div>
      <div className="dtable-body" ref={scrollRef} style={maxHeight ? { maxHeight } : undefined}>
        {rows.length === 0 ? (
          empty ?? null
        ) : useVirtual ? (
          <div style={{ height: virtualizer.getTotalSize(), position: 'relative' }}>
            {virtualizer.getVirtualItems().map((item) => {
              const row = rows[item.index];
              return (
                <div
                  key={rowKey(row)}
                  role="row"
                  className={`dtable-row ${onRowClick ? 'clickable' : ''}`}
                  style={{
                    ...gridStyle,
                    position: 'absolute',
                    top: 0,
                    left: 0,
                    right: 0,
                    height: item.size,
                    transform: `translateY(${item.start}px)`,
                  }}
                  onClick={onRowClick ? () => onRowClick(row) : undefined}
                >
                  {columns.map((column) => (
                    <div
                      key={column.key}
                      role="cell"
                      className={`dtable-cell ${column.align === 'right' ? 'right' : ''}`}
                    >
                      {column.cell(row, item.index)}
                    </div>
                  ))}
                </div>
              );
            })}
          </div>
        ) : (
          rows.map((row, index) => (
            <div
              key={rowKey(row)}
              role="row"
              className={`dtable-row ${onRowClick ? 'clickable' : ''}`}
              style={gridStyle}
              onClick={onRowClick ? () => onRowClick(row) : undefined}
            >
              {columns.map((column) => (
                <div
                  key={column.key}
                  role="cell"
                  className={`dtable-cell ${column.align === 'right' ? 'right' : ''}`}
                >
                  {column.cell(row, index)}
                </div>
              ))}
            </div>
          ))
        )}
      </div>
    </div>
  );
}
