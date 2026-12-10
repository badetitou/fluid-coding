import type { MarketplacePlugin } from '@fluid-coding/contracts';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { PluginSwitch } from './PluginSwitch';
import { pluginAction, pluginStatus } from './model';

interface PluginRowProps {
  plugin: MarketplacePlugin;
  busy: boolean;
  onInstall: (id: string) => void;
  onToggle: (id: string, enabled: boolean) => void;
}

const TONE = { on: 'text-primary', off: 'text-muted-foreground', none: 'text-muted-foreground' } as const;

/** One catalog plugin: what it is, its install action, and the enable switch. Native buttons, so the
 *  keyboard reaches both. The switch is disabled until the plugin is installed. */
export function PluginRow({ plugin, busy, onInstall, onToggle }: PluginRowProps) {
  const action = pluginAction(plugin);
  const status = pluginStatus(plugin);
  return (
    <li className="flex flex-col gap-3 rounded-lg border bg-card p-3 sm:flex-row sm:justify-between sm:gap-4">
      <div className="grid min-w-0 gap-1">
        <div className="flex flex-wrap items-center gap-2">
          <strong className="break-all">{plugin.id}</strong>
          <span className="text-sm text-muted-foreground">{plugin.version}</span>
          <Badge variant="outline" className={TONE[status.tone]}>
            {status.label}
          </Badge>
        </div>
        <p className="m-0 text-foreground/80">{plugin.description}</p>
        <code className="text-sm text-muted-foreground" title={plugin.checksum}>
          sha256 {plugin.checksum.slice(0, 12)}
        </code>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        <Button
          type="button"
          size="sm"
          disabled={busy || action.disabled}
          aria-label={`${action.label} ${plugin.id}`}
          onClick={() => onInstall(plugin.id)}
        >
          {busy ? 'Working…' : action.label}
        </Button>
        <PluginSwitch id={plugin.id} enabled={plugin.enabled} disabled={!plugin.installed || busy} onToggle={onToggle} />
      </div>
    </li>
  );
}
