import { statusLine, type BrowserPanelState } from './model';

interface BrowserPanelViewProps {
  view: BrowserPanelState;
  onAddress(address: string): void;
  onOpen(): void;
}

/** The address field, the status line and the visible text of the page the agent browser holds. */
export function BrowserPanelView({ view, onAddress, onOpen }: BrowserPanelViewProps) {
  const page = view.page;
  return (
    <section className="browser-panel" aria-label="Agent browser">
      <form className="browser-address" onSubmit={(event) => { event.preventDefault(); onOpen(); }}>
        <input type="text" inputMode="url" autoComplete="off" spellCheck={false}
          aria-label="Page address" placeholder="https://example.com" value={view.address}
          onChange={(event) => onAddress(event.target.value)} />
        <button type="submit" disabled={view.loading}>{view.loading ? 'Opening…' : 'Open'}</button>
      </form>
      <p className="browser-status" role={view.error ? 'alert' : 'status'} aria-live="polite"
        data-error={view.error ? 'true' : 'false'}>{statusLine(view)}</p>
      {page ? (
        <article className="browser-page" aria-busy={view.loading}>
          <header>
            <strong>{page.title ?? 'Untitled page'}</strong>
            <span>{page.url}</span>
          </header>
          <p className="browser-text">
            {page.text || 'This page has no visible text. Pages that need JavaScript can look empty.'}
          </p>
        </article>
      ) : null}
    </section>
  );
}
