import type { BuiltinPlugin } from '@fluid-coding/contracts';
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
    <div className="builtin-groups">
      {builtinGroups(builtins).map((group) => (
        <section key={group.kind} aria-label={`Built-in ${group.title}`}>
          <h3 className="builtin-group-title">{group.title}</h3>
          <ul className="plugin-list">
            {group.plugins.map((plugin) => (
              <li key={plugin.id} className="plugin-row">
                <div className="plugin-main">
                  <div className="plugin-title">
                    <strong>{plugin.label}</strong>
                    <code className="plugin-version">{plugin.id}</code>
                    {plugin.required ? <span className="plugin-status is-none">Required</span> : null}
                  </div>
                </div>
                <div className="plugin-actions">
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
