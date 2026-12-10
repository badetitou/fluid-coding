import type { TagDefinitions, TagError, TagProviderStatus, TagReport } from '@fluid-coding/contracts';
import { removeConcept } from './edit';
import { ConceptEditor } from './ConceptEditor';
import type { ConceptView } from './model';
import { ProviderBanner } from './ProviderBanner';
import { TagEditor, type TagEditorActions } from './TagEditor';

/** What the editor reads besides the selection. */
export interface EditorData {
  defs: TagDefinitions;
  report: TagReport | null;
  problems: ReadonlyMap<string, TagError[]>;
  providers: readonly TagProviderStatus[];
  /** Current time in Unix seconds. */
  now: number;
  previewing: string | null;
}

interface EditorPaneProps {
  view: ConceptView | null;
  tagId: string | null;
  data: EditorData;
  actions: TagEditorActions;
  onCreateConcept: () => void;
  onCrateTemplate: () => void;
}

/** The middle column: the open concept or tag, or the first-run invitation when there is no concept. */
export function EditorPane({ view, tagId, data, actions, onCreateConcept, onCrateTemplate }: EditorPaneProps) {
  if (!view) {
    return (
      <main className="panel tags-editor" aria-label="Editor">
        <div className="tags-empty">
          <h2>No tag concept yet</h2>
          <p>
            A concept is a dimension such as Layer or Ownership. It holds tags, says which entity kinds it applies to, and whether an
            entity may carry one tag of it or several.
          </p>
          <div className="tags-row">
            <button type="button" className="btn btn-primary" onClick={onCrateTemplate}>
              Start from crate rule
            </button>
            <button type="button" className="btn" onClick={onCreateConcept}>
              Create an empty concept
            </button>
          </div>
          <p className="tags-hint">
            The template creates a &quot;Crate&quot; concept that generates one tag per Cargo workspace member.
          </p>
        </div>
      </main>
    );
  }
  const tag = tagId ? view.tags.find((candidate) => candidate.id === tagId) : undefined;
  const provider = data.providers.find((candidate) => candidate.id === view.concept.source);
  return (
    <main className="panel tags-editor" aria-label="Editor">
      {provider ? <ProviderBanner provider={provider} now={data.now} /> : null}
      {tag ? (
        <TagEditor
          tag={tag}
          view={view}
          defs={data.defs}
          report={data.report}
          problems={data.problems}
          previewing={data.previewing}
          actions={actions}
        />
      ) : (
        <ConceptEditor
          view={view}
          problems={data.problems.get(view.concept.id) ?? []}
          edit={actions.edit}
          onDelete={() =>
            actions.ask({
              kind: 'confirm',
              confirmation: {
                title: 'Delete concept?',
                message: `Delete "${view.concept.name}" with its tags and rules? This is applied on Save.`,
                confirmLabel: 'Delete concept',
              },
              run: () => actions.edit((current) => removeConcept(current, view.concept.id)),
            })
          }
        />
      )}
    </main>
  );
}
