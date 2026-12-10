import { Icon } from '../Icon';
import { activeSettings, settingsLayout, type ViewSetting } from './viewSetting';
import './ViewSettings.css';

interface ViewSettingsProps {
  settings: readonly ViewSetting[];
}

function SettingSwitch({ setting }: { setting: ViewSetting }) {
  return (
    <label className="view-setting" data-disabled={setting.disabled || undefined} title={setting.reason}>
      <input
        type="checkbox"
        role="switch"
        checked={setting.checked}
        disabled={setting.disabled}
        onChange={(event) => setting.onChange(event.target.checked)}
      />
      <span>{setting.label}</span>
    </label>
  );
}

/**
 * The switches a view declares. A few sit inline at the right of the header: they are read at a
 * glance, without opening anything. Too many stop fitting as a row, so they fold into one
 * "View options" dropdown; a view never grows its own toolbar checkboxes.
 */
export function ViewSettings({ settings }: ViewSettingsProps) {
  if (settingsLayout(settings) === 'inline') {
    return (
      <div className="view-settings" role="group" aria-label="View settings">
        {settings.map((setting) => (
          <SettingSwitch key={setting.id} setting={setting} />
        ))}
      </div>
    );
  }
  const active = activeSettings(settings);
  return (
    <details className="view-settings-menu">
      <summary className="view-settings-toggle">
        <Icon name="settings" />
        <span>View options</span>
        {active > 0 ? <span className="view-settings-count">{active}</span> : null}
      </summary>
      <div className="view-settings-panel">
        {settings.map((setting) => (
          <SettingSwitch key={setting.id} setting={setting} />
        ))}
      </div>
    </details>
  );
}
