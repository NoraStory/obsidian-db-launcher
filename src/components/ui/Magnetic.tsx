import { motion, useReducedMotion } from 'motion/react';
import { useRef, useState } from 'react';
import type { PointerEvent, ReactNode } from 'react';

interface Props {
  children: ReactNode;
  strength?: number;
  radius?: number;
}

/**
 * Motion Prompt #084 Magnetic button：指针靠近时按钮被轻微吸向指针，离开后弹回。
 * 这里把吸附幅度收得很小，避免打断桌面工具的点击手感。
 */
export function Magnetic({ children, strength = 0.16, radius = 110 }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const reduce = useReducedMotion();

  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    if (reduce || !ref.current) return;
    const rect = ref.current.getBoundingClientRect();
    const dx = event.clientX - (rect.left + rect.width / 2);
    const dy = event.clientY - (rect.top + rect.height / 2);
    if (Math.hypot(dx, dy) < radius) {
      setOffset({ x: dx * strength, y: dy * strength });
    } else if (offset.x !== 0 || offset.y !== 0) {
      setOffset({ x: 0, y: 0 });
    }
  }

  const resting = offset.x === 0 && offset.y === 0;

  return (
    <motion.div
      ref={ref}
      onPointerMove={onPointerMove}
      onPointerLeave={() => setOffset({ x: 0, y: 0 })}
      animate={offset}
      transition={resting ? { type: 'spring', stiffness: 260, damping: 18 } : { duration: 0.08 }}
      style={{ display: 'inline-flex' }}
    >
      {children}
    </motion.div>
  );
}
