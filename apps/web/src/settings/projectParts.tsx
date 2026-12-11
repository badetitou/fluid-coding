import { Input } from '@/components/ui/input';
import { SettingLabel, SettingRow, SettingsError } from './parts';

export const kvClass =
  'm-0 grid grid-cols-[auto_1fr] items-baseline gap-x-4 gap-y-1 text-sm [&_dt]:text-muted-foreground [&_dd]:m-0 [&_dd]:min-w-0 [&_dd]:break-words';

export function ReconfigureLink() {
  return (
    <a
      className="mt-3 inline-block text-sm text-muted-foreground underline underline-offset-3 hover:text-primary focus-visible:rounded-sm focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none"
      href="/setup"
    >
      Reconfigure this project
    </a>
  );
}

interface ListFieldProps {
  label: string;
  description?: string;
  value: string;
  onChange(value: string): void;
}

export function ListField({ label, description, value, onChange }: ListFieldProps) {
  return (
    <SettingRow>
      <SettingLabel label={label} description={description} htmlFor={`field-${label}`} />
      <Input
        id={`field-${label}`}
        type="text"
        className="h-8 w-full font-mono text-sm sm:w-64"
        aria-label={label}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      />
    </SettingRow>
  );
}

export function ProjectError({ error }: { error: string | null }) {
  if (!error) return null;
  return (
    <SettingsError>Could not load or save project settings: {error}</SettingsError>
  );
}

