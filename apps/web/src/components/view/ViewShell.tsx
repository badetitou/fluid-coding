import type { ReactNode } from 'react';
import { ViewSettings } from './ViewSettings';
import type { ViewSetting } from './viewSetting';
import './ViewShell.css';

interface ViewShellProps {
  children: ReactNode;
  /** Top-right controls of this answer: pills and buttons. */
  actions?: ReactNode;
  /** One muted line about the answer, such as what the change reaches. */
  summary?: ReactNode;
  /** Filters and secondary controls, between the header and the body. */
  toolbar?: ReactNode;
  /** Switches the view offers; the shell draws them right of the actions, folded into a menu when
   * there are too many. */
  settings?: readonly ViewSetting[];
  /** Page class of the tab's own layout. */
  className?: string;
  /** The body is loading or running. */
  busy?: boolean;
}

/**
 * The structure every review tab renders in: an optional header (one summary line, actions, then the
 * view's declared settings), an optional toolbar and the body. There is no title here: the review bar
 * already names the tab.
 */
export function ViewShell({ children, actions, summary, toolbar, settings, className, busy }: ViewShellProps) {
  const hasSettings = settings !== undefined && settings.length > 0;
  const head = actions || summary || hasSettings ? (
    <header className="view-head">
      {summary ? <p className="view-summary">{summary}</p> : null}
      {actions || hasSettings ? (
        <div className="view-actions">
          {actions}
          {hasSettings ? <ViewSettings settings={settings} /> : null}
        </div>
      ) : null}
    </header>
  ) : null;
  return (
    <section className={className ? `page view-page ${className}` : 'page view-page'} aria-busy={busy || undefined}>
      {head}
      {toolbar ? <div className="view-toolbar">{toolbar}</div> : null}
      <div className="view-body">{children}</div>
    </section>
  );
}
