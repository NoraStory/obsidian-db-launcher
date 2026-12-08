import * as RadixDialog from '@radix-ui/react-dialog';
import type { ReactNode } from 'react';
import { GlassSurface } from './GlassSurface';

export const DialogTitle = RadixDialog.Title;
export const DialogClose = RadixDialog.Close;

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  className?: string;
  children: ReactNode;
}

export function Dialog({ open, onOpenChange, className = '', children }: Props) {
  return (
    <RadixDialog.Root open={open} onOpenChange={onOpenChange}>
      {open ? (
        <RadixDialog.Portal>
          <RadixDialog.Overlay className="overlay" />
          <RadixDialog.Content className={`dialog ${className}`.trim()} aria-describedby={undefined}>
            <GlassSurface radius={28} bezel={20} blur={12} variant="tint" />
            {children}
          </RadixDialog.Content>
        </RadixDialog.Portal>
      ) : null}
    </RadixDialog.Root>
  );
}
