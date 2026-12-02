import type { MarketplacePlugin } from '@fluid-coding/contracts';
import { pluginAction, pluginStatus } from './model';

interface PluginRowProps {
  plugin: MarketplacePlugin;
  busy: boolean;
  onInstall: (id: string) => void;
  onToggle: (id: string, enabled: boolean) => void;
}

/** One catalog plugin: what it is, its install action, and the enable switch. Native buttons, so the
 *  keyboard reaches both. The switch is disabled until the plugin is installed. */
export function PluginRow({ plugin, busy, onInstall, onToggle }: PluginRowProps) {
  const action = pluginAction(plugin);
  const status = pluginStatus(plugin);
  return (
    <li className="plugin-row">
      <div className="plugin-main">
        <div className="plugin-title">
          <strong>{plugin.id}</strong>
          <span className="plugin-version">{plugin.version}</span>
          <span className={`plugin-status is-${status.tone}`}>{status.label}</span>
        </div>
        <p className="plugin-description">{plugin.description}</p>
        <code className="plugin-checksum" title={plugin.checksum}>
          sha256 {plugin.checksum.slice(0, 12)}
        </code>
      </div>
      <div className="plugin-actions">
        <button
          type="button"
          className="btn btn-small btn-primary"
          disabled={busy || action.disabled}
          aria-label={`${action.label} ${plugin.id}`}
          onClick={() => onInstall(plugin.id)}
        >
          {busy ? 'Working…' : action.label}
        </button>
        <button
          type="button"
          role="switch"
          className="plugin-switch"
          aria-checked={plugin.enabled}
          aria-label={`Enabled: ${plugin.id}`}
          disabled={!plugin.installed || busy}
          onClick={() => onToggle(plugin.id, !plugin.enabled)}
        >
          <span className="plugin-switch-track" aria-hidden="true" />
          <span>{plugin.enabled ? 'Enabled' : 'Disabled'}</span>
        </button>
      </div>
    </li>
  );
}
