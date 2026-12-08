import { useEffect, useRef, useState } from 'react';

/**
 * Motion Prompt #007 Count-up：数值在短时间内缓动到目标值。
 * 遵循系统“减少动态效果”设置。
 */
export function useCountUp(target: number, duration = 480): number {
  const [value, setValue] = useState(target);
  const displayRef = useRef(target);

  useEffect(() => {
    const reduce =
      typeof window !== 'undefined' &&
      window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
    if (reduce || !Number.isFinite(target)) {
      displayRef.current = target;
      setValue(target);
      return;
    }
    const from = displayRef.current;
    if (from === target) return;

    let frame = 0;
    const start = performance.now();
    const tick = (now: number) => {
      const progress = Math.min(1, (now - start) / duration);
      const eased = 1 - Math.pow(1 - progress, 3);
      const next = from + (target - from) * eased;
      displayRef.current = next;
      setValue(next);
      if (progress < 1) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [target, duration]);

  return value;
}
