import * as AlertDialog from '@radix-ui/react-alert-dialog';
import { Button } from './Button';
import { GlassSurface } from './GlassSurface';

interface Props {
  open: boolean;
  title: string;
  description?: string;
  confirmLabel?: string;
  danger?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel = '确认',
  danger = false,
  onConfirm,
  onCancel,
}: Props) {
  return (
    <AlertDialog.Root open={open} onOpenChange={(next) => { if (!next) onCancel(); }}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className="overlay" />
        <AlertDialog.Content className="dialog dialog--sm">
          <GlassSurface radius={28} bezel={18} blur={12} variant="tint" />
          <div className="dialog-head">
            <div>
              <AlertDialog.Title asChild>
                <h2>{title}</h2>
              </AlertDialog.Title>
              {description ? (
                <AlertDialog.Description asChild>
                  <p>{description}</p>
                </AlertDialog.Description>
              ) : null}
            </div>
          </div>
          <div className="dialog-foot">
            <span className="spacer" />
            <AlertDialog.Cancel asChild>
              <Button variant="ghost" onClick={onCancel}>
                取消
              </Button>
            </AlertDialog.Cancel>
            <AlertDialog.Action asChild>
              <Button variant={danger ? 'danger' : 'primary'} onClick={onConfirm}>
                {confirmLabel}
              </Button>
            </AlertDialog.Action>
          </div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}
