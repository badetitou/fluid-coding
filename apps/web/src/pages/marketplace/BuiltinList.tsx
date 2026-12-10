import type { BuiltinPlugin } from '@fluid-coding/contracts';
import { Badge } from '@/components/ui/badge';
import { PluginSwitch } from './PluginSwitch';
import { builtinGroups } from './model';

interface BuiltinListProps {
  builtins: BuiltinPlugin[];
  busyId: string | null;
  onToggle: (id: string, enabled: boolean) => void;
}

/** The plugins that ship with fluid-coding, grouped by port, each with its switch. A required one
 *  (the Workspace) shows its switch locked on. */
export function BuiltinList({ builtins, busyId, onToggle }: BuiltinListProps) {
  return (
    <div className="grid gap-3">
      {builtinGroups(builtins).map((group) => (
        <section key={group.kind} aria-label={`Built-in ${group.title}`}>
          <h3 className="mt-3 text-sm font-medium text-muted-foreground">{group.title}</h3>
          <ul className="m-0 mt-3 grid list-none gap-2.5 p-0">
            {group.plugins.map((plugin) => (
              <li key={plugin.id} className="flex items-center justify-between gap-4 rounded-lg border bg-card p-3">
                <div className="flex min-w-0 flex-wrap items-center gap-2">
                  <strong>{plugin.label}</strong>
                  <code className="break-all text-sm text-muted-foreground">{plugin.id}</code>
                  {plugin.required ? <Badge variant="outline" className="text-muted-foreground">Required</Badge> : null}
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <PluginSwitch
                    id={plugin.id}
                    enabled={plugin.enabled}
                    disabled={plugin.required || busyId === plugin.id}
                    onToggle={onToggle}
                  />
                </div>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
