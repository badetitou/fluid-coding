import { useEffect, useState, type HTMLAttributes } from 'react';
import type { InspectResponse } from '@fluid-coding/contracts';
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
    <header className="insp-head" tabIndex={0} aria-label="Window bar: arrow keys move the window" {...handle}>
      <div className="insp-title">
        <h2 id={titleId}>
          {header ? header.name : 'Entity'} {header ? <Pill>{header.kind}</Pill> : null}
        </h2>
        {header && header.container.length > 0 ? <p className="insp-path">{containerPath(header.container)}</p> : null}
        {where ? <p className="insp-path" title={where}>{where}</p> : null}
        <p className="insp-key">
          <code title={entityKey}>{entityKey}</code>
          <button type="button" className="insp-copy" onClick={() => void copyText(entityKey).then((ok) => setCopy(ok ? 'copied' : 'failed'))}>
            {copy === 'copied' ? 'Copied' : copy === 'failed' ? 'Copy failed' : 'Copy key'}
          </button>
        </p>
      </div>
      <button type="button" className="insp-close" aria-label="Close inspector" onClick={onClose}>×</button>
    </header>
  );
}
