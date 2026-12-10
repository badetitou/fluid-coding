import { useMemo, useState } from 'react';
import { EmptyState } from '../../components/EmptyState';
import { PageHeader } from '../../components/PageHeader';
import { addCrateConcept, cleanOrphans } from './edit';
import { DialogHost, type DialogRequest } from './DialogHost';
import { EditorPane } from './EditorPane';
import { ConceptNav } from './ConceptNav';
import { conceptViews, errorsBySubject, isDirty } from './model';
import { PreviewPane } from './PreviewPane';
import { ProviderPanel } from './ProviderPanel';
import { NO_SELECTION, validSelection, type Selection } from './selection';
import { SaveBanner } from './SaveBanner';
import { useRulePreview } from './useRulePreview';
import { useTagCatalog } from './useTagCatalog';
import './tags.css';

/** Tag concepts, tags and their rules, with a live preview of what they reach (ADR-0070). */
export function TagsPage() {
  const state = useTagCatalog();
  const rulePreview = useRulePreview();
  const [selected, setSelected] = useState<Selection>(NO_SELECTION);
  const [dialog, setDialog] = useState<DialogRequest | null>(null);
  const { catalog, draft } = state;
  const now = useMemo(() => Math.floor(Date.now() / 1000), [catalog]);

  if (state.loadError) {
    return (
      <div className="page tags-page">
        <PageHeader title="Tags" />
        <EmptyState
          role="alert"
          title="Tags could not be loaded"
          detail={state.loadError}
          action={<button type="button" className="btn" onClick={state.reload}>Retry</button>}
        />
      </div>
    );
  }
  if (!catalog || !draft) {
    return (
      <div className="page tags-page" aria-busy="true">
        <PageHeader title="Tags" />
        <EmptyState role="status" title="Loading tags…" />
      </div>
    );
  }

  const views = conceptViews(draft, catalog);
  const selection = validSelection(selected, draft, catalog);
  const view = views.find((candidate) => candidate.concept.id === selection.conceptId) ?? null;
  const tag = view?.tags.find((candidate) => candidate.id === selection.tagId) ?? null;
  const dirty = isDirty(draft, catalog.definitions);
  const report = state.report.status === 'ready' ? state.report.report : null;
  const problems = errorsBySubject(state.saveProblem?.errors ?? []);
  const select = (next: Selection) => {
    rulePreview.clear();
    setSelected(next);
  };
  const previewRule = (ruleId: string, scope: Parameters<typeof rulePreview.run>[2]) => {
    const rule = draft.tags.flatMap((t) => t.rules).find((r) => r.id === ruleId);
    if (rule) rulePreview.run(ruleId, rule.spec, scope);
  };
  const targets = draft.concepts.filter((concept) => !concept.generator);

  return (
    <div className="page tags-page">
      <PageHeader
        title="Tags"
        actions={
          <>
            {dirty ? <span className="tags-dirty" role="status">Unsaved changes</span> : null}
            <button type="button" className="btn" disabled={!dirty} onClick={state.discard}>Discard</button>
            <button
              type="button"
              className="btn btn-primary"
              disabled={!dirty || state.saving}
              title={state.saveProblem ? 'Fix the marked problems before saving' : undefined}
              onClick={state.save}
            >
              {state.saving ? 'Saving…' : 'Save'}
            </button>
          </>
        }
      />
      {state.saveProblem ? <SaveBanner problem={state.saveProblem} /> : null}
      {state.actionError ? <p className="tags-error" role="alert">{state.actionError}</p> : null}
      <ProviderPanel
        providers={catalog.providers}
        consumers={catalog.consumers}
        busyId={state.busyProvider}
        now={now}
        onToggle={state.setProvider}
        onRecompute={state.recompute}
      />
      <div className="tags-grid">
        <ConceptNav
          views={views}
          selection={selection}
          report={report}
          onSelect={select}
          onAddTag={(conceptId, conceptName) => setDialog({ kind: 'tag', conceptId, conceptName })}
          onAddConcept={() => setDialog({ kind: 'concept' })}
        />
        <EditorPane
          view={view}
          tagId={selection.tagId}
          data={{ defs: draft, report, problems, providers: catalog.providers, now, previewing: rulePreview.ruleId }}
          actions={{ edit: state.setDraft, ask: setDialog, preview: previewRule, canAdopt: !dirty }}
          onCreateConcept={() => setDialog({ kind: 'concept' })}
          onCrateTemplate={() => {
            const created = addCrateConcept(draft);
            state.setDraft(() => created.defs);
            select({ conceptId: created.id, tagId: null });
          }}
        />
        <PreviewPane
          view={view}
          tag={tag}
          report={state.report}
          rule={rulePreview.state}
          provider={catalog.providers.find((candidate) => candidate.id === view?.concept.source)}
          dirty={dirty}
          actions={{
            retry: state.reloadReport,
            closeRule: rulePreview.clear,
            cleanOrphans: () => report && state.setDraft((current) => cleanOrphans(current, report.orphans)),
          }}
        />
      </div>
      <DialogHost
        request={dialog}
        defs={draft}
        targets={targets}
        edit={state.setDraft}
        select={select}
        adopt={state.adopt}
        close={() => setDialog(null)}
      />
    </div>
  );
}
