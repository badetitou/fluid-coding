import type { RulePreview, Tag, TagProviderStatus } from '@fluid-coding/contracts';
import { plural, type ConceptView } from './model';
import { ReportBody } from './ReportBody';
import type { ReportState } from './useTagCatalog';
import type { PreviewState } from './useRulePreview';

export interface PreviewActions {
  retry: () => void;
  cleanOrphans: () => void;
  closeRule: () => void;
}

interface PreviewPaneProps {
  view: ConceptView | null;
  tag: Tag | null;
  report: ReportState;
  rule: PreviewState;
  provider: TagProviderStatus | undefined;
  dirty: boolean;
  actions: PreviewActions;
}

function RuleResult({ preview }: { preview: RulePreview }) {
  if (preview.error) return <p className="tags-error" role="alert">{preview.error.message}</p>;
  return (
    <>
      <div className="tags-stat">
        <div>
          <b>{preview.count}</b>
          <span>entities matched by this rule</span>
        </div>
      </div>
      {preview.warning ? <p className="tags-warn">{preview.warning}</p> : null}
      <ul className="tags-list">
        {preview.sample.length === 0 ? <li className="tags-hint">Nothing.</li> : null}
        {preview.sample.map((entity) => (
          <li key={entity.key}>
            <code className="tags-entity" title={entity.key}>{entity.name}</code>
            <span className="tags-pill">{entity.kind}</span>
            <span className="tags-hint">{entity.file ?? ''}</span>
          </li>
        ))}
      </ul>
      {preview.count > preview.sample.length ? (
        <p className="tags-hint">and {preview.count - preview.sample.length} more</p>
      ) : null}
    </>
  );
}

/** The right column: what the open rule, tag or concept reaches, from the server. It never recomputes. */
export function PreviewPane({ view, tag, report, rule, provider, dirty, actions }: PreviewPaneProps) {
  const busy = report.status === 'loading' || rule.status === 'loading';
  if (!view) {
    return (
      <aside className="panel tags-preview" aria-label="Preview" aria-live="polite">
        <h2 className="tags-title">Preview</h2>
        <p className="tags-hint">Create a concept to preview which entities its tags would reach.</p>
      </aside>
    );
  }
  const subject = tag ? `Tag ${tag.name}` : `Concept ${view.concept.name}`;
  return (
    <aside className="panel tags-preview" aria-label="Preview" aria-live="polite" aria-busy={busy}>
      <h2 className="tags-title">Preview</h2>
      <p className="tags-hint">
        {subject}
        {report.status === 'ready'
          ? `, ${plural(report.report.concepts.find((c) => c.conceptId === view.concept.id)?.inScope ?? 0, 'entity', 'entities')} in scope`
          : ''}
      </p>
      {provider && provider.state !== 'ok' ? (
        <p className={provider.state === 'failed' ? 'tags-error' : 'tags-warn'}>
          {provider.label} is {provider.state === 'failed' ? 'failed: its tags are stale' : provider.state === 'idle' ? 'not computed yet' : 'disabled: its tags are not applied'}.
        </p>
      ) : null}
      {dirty ? <p className="tags-hint">Counts reflect the saved definitions. Save to refresh them.</p> : null}
      {rule.status !== 'idle' ? (
        <section aria-label="Rule preview">
          <div className="tags-row">
            <h3 className="tags-eyebrow">Rule preview</h3>
            <button type="button" className="btn btn-small" onClick={actions.closeRule}>
              Close
            </button>
          </div>
          {rule.status === 'loading' ? <p className="tags-hint">Evaluating the rule over the workspace…</p> : null}
          {rule.status === 'indexing' ? <p className="tags-warn">The Model is still indexing. Try again in a moment.</p> : null}
          {rule.status === 'error' ? <p className="tags-error" role="alert">The preview failed: {rule.message}</p> : null}
          {rule.status === 'ready' ? <RuleResult preview={rule.preview} /> : null}
        </section>
      ) : null}
      <ReportBody view={view} tag={tag} report={report} actions={actions} />
    </aside>
  );
}
