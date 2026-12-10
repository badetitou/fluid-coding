import type { ReactNode } from 'react';
import { Label } from '@/components/ui/label';
import {
  Select, SelectContent, SelectItem, SelectTrigger, SelectValue,
} from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { cn } from '@/lib/utils';

/** Explanatory text under a settings panel. */
export function SettingsNote({ children, className }: { children: ReactNode; className?: string }) {
  return <p className={cn('m-0 text-sm text-muted-foreground', className)}>{children}</p>;
}

/** A failure line announced to assistive technology. */
export function SettingsError({ children }: { children: ReactNode }) {
  return (
    <p className="m-0 text-sm break-words text-destructive" role="alert">
      {children}
    </p>
  );
}

/** A label on the left, its control on the right; stacks on a narrow screen. */
export function SettingRow({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1.5 py-1.5">{children}</div>
  );
}

interface SwitchRowProps {
  id: string;
  label: string;
  checked: boolean;
  onChange(checked: boolean): void;
}

/** A labelled on/off setting backed by a Radix switch. */
export function SwitchRow({ id, label, checked, onChange }: SwitchRowProps) {
  return (
    <SettingRow>
      <Label htmlFor={id} className="min-w-0 flex-1 text-sm font-normal">
        {label}
      </Label>
      <Switch id={id} checked={checked} onCheckedChange={onChange} />
    </SettingRow>
  );
}

export interface SelectOption {
  id: string;
  label: string;
}

interface OptionSelectProps {
  id: string;
  options: readonly SelectOption[];
  /** `''` or `null` shows the placeholder. */
  value: string | null;
  onChange(id: string): void;
  disabled?: boolean;
  ariaLabel?: string;
  className?: string;
}

/** Radix select over `{ id, label }` options; the option with an empty id is the placeholder, not a choice. */
export function OptionSelect({
  id, options, value, onChange, disabled, ariaLabel, className,
}: OptionSelectProps) {
  const choices = options.filter((option) => option.id !== '');
  const placeholder = options.find((option) => option.id === '')?.label ?? 'Choose…';
  const selected = choices.find((option) => option.id === value);
  return (
    <Select value={selected ? selected.id : ''} onValueChange={onChange} disabled={disabled}>
      <SelectTrigger id={id} aria-label={ariaLabel} className={cn('min-w-48 max-w-full', className)}>
        <SelectValue placeholder={placeholder}>{selected?.label}</SelectValue>
      </SelectTrigger>
      <SelectContent position="popper">
        {choices.map((option) => (
          <SelectItem key={option.id} value={option.id}>
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
