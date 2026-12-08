import { useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { buildDisplacementMap, supportsGlassRefraction } from '../../lib/glass';

interface Props {
  radius?: number;
  bezel?: number;
  blur?: number;
  variant?: 'clear' | 'tint' | 'ink';
  className?: string;
  style?: CSSProperties;
}

/**
 * 真实背景折射的玻璃表面层。
 * 放在需要玻璃的容器内（容器需 position: relative），内容放在这层之上。
 * 不支持的浏览器自动退化为磨砂 + 高光，而不是只输出 backdrop-blur。
 */
export function GlassSurface({
  radius = 24,
  bezel = 18,
  blur = 12,
  variant = 'tint',
  className = '',
  style,
}: Props) {
  const surfaceRef = useRef<HTMLSpanElement>(null);
  const [map, setMap] = useState('');
  const [size, setSize] = useState({ width: 0, height: 0 });
  const rawId = useId();
  const filterId = `liquid-glass-${rawId.replace(/[^a-zA-Z0-9_-]/g, '')}`;
  const supported = useMemo(() => supportsGlassRefraction(), []);

  useLayoutEffect(() => {
    const element = surfaceRef.current;
    if (!element) return;
    let frame = 0;

    const update = () => {
      const rect = element.getBoundingClientRect();
      const width = Math.round(rect.width);
      const height = Math.round(rect.height);
      if (width < 4 || height < 4) return;
      setSize({ width, height });
      setMap(
        buildDisplacementMap(
          width,
          height,
          Math.min(radius, width / 2, height / 2),
          Math.min(bezel, Math.min(width, height) / 3),
        ),
      );
    };

    const schedule = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(update);
    };

    schedule();
    const observer = new ResizeObserver(schedule);
    observer.observe(element);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, [radius, bezel]);

  const filterValue = supported && map
    ? `blur(${blur}px) saturate(1.4) url(#${filterId})`
    : `blur(${blur}px) saturate(1.4)`;

  return (
    <>
      {supported && map ? (
        <svg className="glass-filter" aria-hidden="true" focusable="false">
          <defs>
            <filter
              id={filterId}
              filterUnits="userSpaceOnUse"
              x="0"
              y="0"
              width={size.width}
              height={size.height}
              colorInterpolationFilters="sRGB"
            >
              <feImage
                href={map}
                x="0"
                y="0"
                width={size.width}
                height={size.height}
                preserveAspectRatio="none"
                result="displacement"
              />
              <feDisplacementMap
                in="SourceGraphic"
                in2="displacement"
                scale={bezel * 1.15}
                xChannelSelector="R"
                yChannelSelector="G"
              />
            </filter>
          </defs>
        </svg>
      ) : null}
      <span
        ref={surfaceRef}
        className={`glass-surface glass-surface--${variant} ${className}`.trim()}
        style={{
          borderRadius: radius,
          backdropFilter: filterValue,
          WebkitBackdropFilter: filterValue,
          ...style,
        }}
        aria-hidden="true"
      />
    </>
  );
}
