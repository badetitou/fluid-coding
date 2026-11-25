import { Panel } from '../Panel';

interface PermissionConsentProps {
  required: string[];
  allowed: readonly string[];
  onChange(permission: string, allowed: boolean): void;
}

export function PermissionConsent({ required, allowed, onChange }: PermissionConsentProps) {
  if (!required.length) return null;
  return (
    <Panel title="Extra permissions" subtitle="enabled plugins ask for these explicitly">
      <div role="group" aria-label="Allow extra permissions">
        {required.map((permission) => (
          <label key={permission} className="language-row">
            <input
              type="checkbox"
              checked={allowed.includes(permission)}
              onChange={(event) => onChange(permission, event.target.checked)}
            />
            <span className="language-name">
              <strong>{permission}</strong>
              <span>Allow this plugin capability for the applied project.</span>
            </span>
          </label>
        ))}
      </div>
      <p className="panel-note">Apply stays disabled until every listed permission is allowed.</p>
    </Panel>
  );
}
