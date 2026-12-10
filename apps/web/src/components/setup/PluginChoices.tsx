import type { PluginManifest, SetupPluginChoice } from '@fluid-coding/contracts';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { Note } from './Field';

interface PluginChoicesProps {
  choices: SetupPluginChoice[];
  plugins: readonly PluginManifest[];
  onToggle(pluginId: string): void;
}

export function PluginChoices({ choices, plugins, onToggle }: PluginChoicesProps) {
  if (!choices.length) {
    return <Note>No plugins were proposed for this project.</Note>;
  }
  const labels = new Map(plugins.map((plugin) => [plugin.id, plugin.label]));
  return (
    <ul className="grid gap-2">
      {choices.map((choice) => {
        const name = labels.get(choice.id) ?? choice.id;
        return (
          <li key={choice.id} className="flex flex-wrap items-center gap-x-2 gap-y-1 border-b border-line-soft pb-2">
            <Label className="min-w-30 flex-1 flex-wrap gap-2">
              <Checkbox
                checked={choice.enabled}
                onCheckedChange={() => onToggle(choice.id)}
                aria-label={`Enable ${name}`}
              />
              <strong>{name}</strong>
              <code className="rounded-sm bg-muted px-1.5 py-0.5 font-mono text-sm font-normal">{choice.id}</code>
            </Label>
            <Note className="basis-full sm:basis-auto">{choice.reason || 'No reason supplied.'}</Note>
          </li>
        );
      })}
    </ul>
  );
}
