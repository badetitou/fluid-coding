import type { TagDefinitions, TagError, TagKind } from '@fluid-coding/contracts';
import { patchConcept, setMode, toggleScope } from './edit';
import { TAG_KINDS, type ConceptView } from './model';
import { Precedence } from './Precedence';

interface ConceptEditorProps {
  view: ConceptView;
  problems: readonly TagError[];
  edit: (change: (current: TagDefinitions) => TagDefinitions) => void;
  onDelete: () => void;
}

/** One concept: name, description, the entity kinds it applies to, exclusive or multi, and its generator. */
export function ConceptEditor({ view, problems, edit, onDelete }: ConceptEditorProps) {
  const { concept, provided } = view;
  const patch = (change: Parameters<typeof patchConcept>[2]) => edit((defs) => patchConcept(defs, concept.id, change));
  return (
    <>
      <h2 className="tags-title">
        Concept: {concept.name}{' '}
        <span className={`tags-pill ${provided ? 'tags-pill-plugin' : ''}`}>
          {provided ? `Plugin: ${concept.source ?? ''}` : 'Source: You'}
        </span>
      </h2>
      {problems.map((problem) => (
        <p key={problem.message} className="tags-error" role="alert">
          {problem.message}
        </p>
      ))}
      <label className="tags-field">
        Name
        <input type="text" value={concept.name} disabled={provided} onChange={(e) => patch({ name: e.target.value })} />
      </label>
      <label className="tags-field">
        Description
        <textarea value={concept.description} disabled={provided} onChange={(e) => patch({ description: e.target.value })} />
      </label>
      <fieldset className="tags-fieldset" disabled={provided}>
        <legend>Applies to entity kinds</legend>
        <div className="tags-row">
          {TAG_KINDS.map((kind: TagKind) => (
            <label key={kind} className="tags-check">
              <input
                type="checkbox"
                checked={concept.scope.includes(kind)}
                onChange={(e) => patch({ scope: toggleScope(concept.scope, kind, e.target.checked) })}
              />
              {kind}
            </label>
          ))}
        </div>
      </fieldset>
      <fieldset className="tags-fieldset" disabled={provided}>
        <legend>Tags per entity</legend>
        <div className="tags-row">
          <label className="tags-check">
            <input
              type="radio"
              name={`mode-${concept.id}`}
              checked={concept.mode === 'exclusive'}
              onChange={() => edit((defs) => setMode(defs, concept.id, 'exclusive'))}
            />
            Exclusive: one tag
          </label>
          <label className="tags-check">
            <input
              type="radio"
              name={`mode-${concept.id}`}
              checked={concept.mode === 'multi'}
              onChange={() => edit((defs) => setMode(defs, concept.id, 'multi'))}
            />
            Multi: several tags
          </label>
        </div>
      </fieldset>
      {provided ? null : (
        <div className="tags-note">
          <label className="tags-check">
            <input
              type="checkbox"
              checked={concept.generator !== undefined}
              onChange={(e) => patch({ generator: e.target.checked ? { template: '{crate}' } : undefined })}
            />
            Generate one tag per workspace member
          </label>
          {concept.generator ? (
            <label className="tags-field">
              Tag name template
              <input
                type="text"
                value={concept.generator.template}
                onChange={(e) => patch({ generator: { template: e.target.value } })}
              />
              <span className="tags-hint">
                Generated tags are read-only and follow the Cargo workspace; their colour and pattern cycle automatically.
              </span>
            </label>
          ) : null}
        </div>
      )}
      <Precedence />
      {provided ? (
        <p className="tags-hint">Plugin concepts cannot be edited or deleted here. Disable the provider to stop applying them.</p>
      ) : (
        <div className="tags-row">
          <button type="button" className="btn btn-small btn-danger" onClick={onDelete}>
            Delete concept
          </button>
        </div>
      )}
    </>
  );
}
