import type { LlmProvider } from '@fluid-coding/contracts';
import { Input } from '@/components/ui/input';
import { Pill } from '../components/Pill';

interface LlmProviderRowProps {
  provider: LlmProvider;
  command: string;
  onCommand(value: string): void;
}

export function LlmProviderRow({ provider, command, onCommand }: LlmProviderRowProps) {
  return (
    <li
      className="grid grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1.5 border-b border-line-soft py-2.5 last:border-b-0 sm:grid-cols-[8rem_auto_1fr]"
      data-provider={provider.id}
    >
      <strong className="min-w-0 break-words">{provider.label}</strong>
      <Pill tone={provider.detected ? 'good' : 'muted'} dot mono={false}>
        {provider.detected ? 'Detected' : 'Not found'}
      </Pill>
      <div className="col-span-full flex min-w-0 items-center gap-2 sm:col-span-1">
        <Input
          type="text"
          className="h-8 min-w-0 flex-1 font-mono text-sm"
          aria-label={`Command override for ${provider.label}`}
          value={command}
          onChange={(event) => onCommand(event.target.value)}
          spellCheck={false}
        />
        <span className="shrink-0 text-xs text-muted-foreground">{provider.source}</span>
      </div>
      {!provider.detected && provider.installHint ? (
        <p className="col-span-full m-0 text-sm break-words text-muted-foreground">
          Needs its ACP adapter: <code>{provider.installHint}</code>
        </p>
      ) : null}
      {provider.detected && provider.path ? (
        <code className="col-span-full text-xs break-all text-muted-foreground">{provider.path}</code>
      ) : null}
    </li>
  );
}
