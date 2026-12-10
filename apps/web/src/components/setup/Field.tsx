import type { ReactNode } from 'react';
import { Label } from '@/components/ui/label';

/** A labelled form control: the label wraps the control, so a click on the text focuses it. */
export function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Label className="min-w-0 flex-1 flex-col items-stretch gap-1.5 text-muted-foreground">
      {label}
      {children}
    </Label>
  );
}

/** A row of fields that stacks on a phone. */
export function FieldRow({ children }: { children: ReactNode }) {
  return <div className="flex items-end gap-2 max-sm:flex-col max-sm:items-stretch">{children}</div>;
}

/** A muted explanatory line under a control. */
export function Note({ children, className }: { children: ReactNode; className?: string }) {
  return <p className={`text-sm leading-relaxed text-muted-foreground [overflow-wrap:anywhere] ${className ?? ''}`.trim()}>{children}</p>;
}
