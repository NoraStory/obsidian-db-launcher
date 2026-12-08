import type { ReactNode } from 'react';

interface Props {
  label?: ReactNode;
  hint?: ReactNode;
  error?: string | null;
  children: ReactNode;
}

export function Field({ label, hint, error, children }: Props) {
  return (
    <div className="field">
      {label ? <span className="label">{label}</span> : null}
      {children}
      {error ? <small className="error">{error}</small> : hint ? <small>{hint}</small> : null}
    </div>
  );
}
