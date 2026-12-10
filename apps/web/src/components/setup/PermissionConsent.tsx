import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { Panel } from '../Panel';
import { Note } from './Field';

interface PermissionConsentProps {
  required: string[];
  allowed: readonly string[];
  onChange(permission: string, allowed: boolean): void;
}

export function PermissionConsent({ required, allowed, onChange }: PermissionConsentProps) {
  if (!required.length) return null;
  return (
    <Panel title="Extra permissions" subtitle="enabled plugins ask for these explicitly">
      <div role="group" aria-label="Allow extra permissions" className="grid gap-2">
        {required.map((permission) => (
          <Label key={permission} className="items-start gap-2.5 border-b border-line-soft pb-2 leading-snug">
            <Checkbox
              className="mt-0.5"
              checked={allowed.includes(permission)}
              onCheckedChange={(checked) => onChange(permission, checked === true)}
            />
            <span className="grid min-w-0">
              <strong className="[overflow-wrap:anywhere]">{permission}</strong>
              <span className="font-normal text-muted-foreground">
                Allow this plugin capability for the applied project.
              </span>
            </span>
          </Label>
        ))}
      </div>
      <Note className="mt-3">Apply stays disabled until every listed permission is allowed.</Note>
    </Panel>
  );
}
