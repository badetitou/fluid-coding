import { useEffect, useState, type HTMLAttributes } from 'react';
import type { InspectResponse } from '@fluid-coding/contracts';
import { X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Pill } from '../components/Pill';
import { copyText } from './copyKey';
import { containerPath, fileLine } from './model';

type Header = InspectResponse['header'];
type CopyState = 'idle' | 'copied' | 'failed';

interface HeadProps {
  /** Known before the answer: the key being loaded, and the header once it is there. */
  entityKey: string;
  header: Header | null;
  titleId: string;
  onClose: () => void;
  /** Drag and keyboard move handlers of the header. */
  handle: HTMLAttributes<HTMLElement>;
}

/** Header of the window: name, kind, container path, a copyable key, a close button. The bar is the drag handle. */
export function WindowHeader({ entityKey, header, titleId, onClose, handle }: HeadProps) {
  const [copy, setCopy] = useState<CopyState>('idle');
  useEffect(() => {
    if (copy === 'idle') return undefined;
    const timer = setTimeout(() => setCopy('idle'), 1800);
    return () => clearTimeout(timer);
  }, [copy]);
  const where = header ? fileLine(header.file, header.line) : null;
  return (
    <header className="flex max-h-40 flex-none cursor-grab touch-none items-start gap-2 overflow-auto border-b p-3 select-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring active:cursor-grabbing" tabIndex={0} aria-label="Window bar: arrow keys move the window" {...handle}>
      <div className="grid min-w-0 flex-1 gap-0.5 break-words">
        <h2 id={titleId} className="m-0 text-base break-words">
          {header ? header.name : 'Entity'} {header ? <Pill>{header.kind}</Pill> : null}
        </h2>
        {header && header.container.length > 0 ? <p className="m-0 font-mono text-sm break-words text-muted-foreground">{containerPath(header.container)}</p> : null}
        {where ? <p className="m-0 font-mono text-sm break-words text-muted-foreground" title={where}>{where}</p> : null}
        <p className="m-0 flex min-w-0 items-baseline gap-2 font-mono text-sm text-muted-foreground">
          <code className="min-w-0 flex-1 truncate select-text" title={entityKey}>{entityKey}</code>
          <Button type="button" variant="outline" size="xs" onClick={() => void copyText(entityKey).then((ok) => setCopy(ok ? 'copied' : 'failed'))}>
            {copy === 'copied' ? 'Copied' : copy === 'failed' ? 'Copy failed' : 'Copy key'}
          </Button>
        </p>
      </div>
      <Button type="button" variant="ghost" size="icon-sm" className="ml-auto text-muted-foreground" aria-label="Close inspector" onClick={onClose}>
        <X aria-hidden="true" />
      </Button>
    </header>
  );
}
