import type { LlmProvider } from '@fluid-coding/contracts';
import { Input } from '@/components/ui/input';
import { TableCell, TableRow } from '@/components/ui/table';
import { Pill } from '../components/Pill';

interface LlmProviderRowProps {
  provider: LlmProvider;
  command: string;
  onCommand(value: string): void;
}

/** One provider: name, command override and status; the install hint or path sits on a second line. */
export function LlmProviderRow({ provider, command, onCommand }: LlmProviderRowProps) {
  const hint = !provider.detected && provider.installHint ? provider.installHint : null;
  const path = provider.detected ? provider.path : null;
  return (
    <TableRow data-provider={provider.id} className="align-top">
      <TableCell className="py-2.5 font-medium whitespace-normal break-words">
        {provider.label}
        {hint ? (
          <p className="m-0 mt-1 text-xs font-normal break-words text-muted-foreground">
            Needs its ACP adapter: <code>{hint}</code>
          </p>
        ) : null}
        {path ? (
          <code className="mt-1 block text-xs font-normal break-all text-muted-foreground">{path}</code>
        ) : null}
      </TableCell>
      <TableCell className="py-2.5">
        <Input
          type="text"
          className="h-8 min-w-40 font-mono text-sm"
          aria-label={`Command override for ${provider.label}`}
          value={command}
          onChange={(event) => onCommand(event.target.value)}
          spellCheck={false}
        />
        <span className="mt-1 block text-xs text-muted-foreground">{provider.source}</span>
      </TableCell>
      <TableCell className="py-2.5 text-right">
        <Pill tone={provider.detected ? 'good' : 'muted'} dot mono={false}>
          {provider.detected ? 'Detected' : 'Not found'}
        </Pill>
      </TableCell>
    </TableRow>
  );
}
