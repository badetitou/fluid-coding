import { useEffect, useId, useRef } from 'react';
import { InspectError, InspectSkeleton } from './InspectStatus';
import { SectionView } from './SectionView';
import { WindowHeader } from './WindowHeader';
import { closesOnEscape, sectionKey, windowWidth } from './model';
import type { Request } from './store';
import { useInspectEntity } from './useInspectEntity';
import { useWindowPlacement } from './useWindowPlacement';

/** Gives focus back to the control that opened the window, when it is still on the page. */
function restoreFocus(opener: HTMLElement | null): void {
  if (opener && opener.isConnected) opener.focus({ preventScroll: true });
}

/**
 * The floating inspector: a non-modal dialog, draggable by its bar, moved by arrow keys on the bar. Focus
 * moves into it on open and returns to the opener on close; Escape closes it.
 */
export function InspectorWindow({ request, onClose }: { request: Request; onClose: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const { at, handle } = useWindowPlacement(request.anchor, box);
  const [result, retry] = useInspectEntity(request.key);

  useEffect(() => {
    box.current?.focus({ preventScroll: true });
    const opener = request.opener;
    return () => restoreFocus(opener);
  }, [request.opener]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      const active = document.activeElement;
      const inside = !!active && (box.current?.contains(active) ?? false);
      if (closesOnEscape(inside, !active || active === document.body)) onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);

  const header = result.phase === 'ready' ? result.data.header : null;
  return (
    <div
      ref={box}
      className="fixed top-0 left-0 z-70 flex max-h-[min(400px,calc(100dvh-16px))] max-w-[calc(100vw-16px)] flex-col overflow-hidden rounded-lg border bg-popover text-popover-foreground shadow-md outline-none motion-safe:animate-in motion-safe:fade-in-0 motion-safe:duration-150"
      role="dialog"
      aria-labelledby={titleId}
      aria-busy={result.phase === 'loading'}
      tabIndex={-1}
      style={{ transform: `translate(${at.x}px, ${at.y}px)`, width: windowWidth({ width: window.innerWidth, height: window.innerHeight }) }}
    >
      <WindowHeader entityKey={request.key} header={header} titleId={titleId} onClose={onClose} handle={handle} />
      <div className="grid min-h-0 min-w-0 flex-auto content-start gap-3 overflow-auto overscroll-contain p-3">
        {result.phase === 'loading' ? <InspectSkeleton /> : null}
        {result.phase === 'error' ? <InspectError info={result.info} onRetry={retry} /> : null}
        {result.phase === 'ready' ? result.data.sections.map((section) => <SectionView key={sectionKey(section)} section={section} />) : null}
        {result.phase === 'ready' && result.data.sections.length === 0 ? <p className="m-0 text-sm text-muted-foreground">No section applies to this entity.</p> : null}
      </div>
    </div>
  );
}
