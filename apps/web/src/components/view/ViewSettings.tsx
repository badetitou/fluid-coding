import { useId } from 'react';
import { Settings } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Switch } from '@/components/ui/switch';
import { activeSettings, settingsLayout, type ViewSetting } from './viewSetting';

interface ViewSettingsProps {
  settings: readonly ViewSetting[];
}

function SettingSwitch({ setting }: { setting: ViewSetting }) {
  const id = useId();
  return (
    <div
      className="inline-flex items-center gap-1.5 max-sm:min-h-11"
      title={setting.reason}
      data-disabled={setting.disabled || undefined}
    >
      <Switch
        id={id}
        size="sm"
        checked={setting.checked}
        disabled={setting.disabled}
        onCheckedChange={setting.onChange}
      />
      <Label htmlFor={id} className="cursor-pointer font-semibold text-muted-foreground hover:text-foreground">
        {setting.label}
      </Label>
    </div>
  );
}

/**
 * The switches a view declares. A few sit inline at the right of the header: they are read at a
 * glance, without opening anything. Too many stop fitting as a row, so they fold into one
 * "View options" popover; a view never grows its own toolbar checkboxes.
 */
export function ViewSettings({ settings }: ViewSettingsProps) {
  if (settingsLayout(settings) === 'inline') {
    return (
      <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1" role="group" aria-label="View settings">
        {settings.map((setting) => (
          <SettingSwitch key={setting.id} setting={setting} />
        ))}
      </div>
    );
  }
  const active = activeSettings(settings);
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button type="button" variant="outline" size="sm" className="rounded-full">
          <Settings aria-hidden="true" />
          <span>View options</span>
          {active > 0 ? (
            <span className="rounded-full bg-secondary px-1.5 text-xs text-muted-foreground">{active}</span>
          ) : null}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="grid w-auto min-w-44 gap-1 p-1.5">
        {settings.map((setting) => (
          <div key={setting.id} className="rounded-sm px-2 py-1.5 hover:bg-accent">
            <SettingSwitch setting={setting} />
          </div>
        ))}
      </PopoverContent>
    </Popover>
  );
}
