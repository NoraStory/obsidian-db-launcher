import { CheckCircle, WarningCircle } from '@phosphor-icons/react';
import { AnimatePresence, motion } from 'motion/react';
import { GlassSurface } from './GlassSurface';

export interface ToastMessage {
  text: string;
  error?: boolean;
}

export function ToastLayer({ toast }: { toast?: ToastMessage }) {
  return (
    <div className="toast-layer" aria-live="polite">
      <AnimatePresence>
        {toast ? (
          <motion.div
            key={toast.text}
            className={`toast ${toast.error ? 'error' : ''}`}
            initial={{ opacity: 0, x: 24 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: 24 }}
            transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
          >
            <GlassSurface radius={20} bezel={12} blur={12} variant="tint" />
            {toast.error ? <WarningCircle size={18} /> : <CheckCircle size={18} />}
            <span>{toast.text}</span>
            <i className="toast-timer" aria-hidden="true" />
          </motion.div>
        ) : null}
      </AnimatePresence>
    </div>
  );
}
