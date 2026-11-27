import { useId, useState, type FormEvent } from 'react';
import { validateMember, type MemberDraft, type ProviderChoice } from './model';

interface MemberEditorProps {
  initial: MemberDraft;
  providers: ProviderChoice[];
  submitLabel: string;
  locked?: boolean;
  onSubmit: (draft: MemberDraft) => void;
  onCancel: () => void;
}

/** Inline form for one member: role, provider (from the registry), model, instructions. */
export function MemberEditor({
  initial,
  providers,
  submitLabel,
  locked = false,
  onSubmit,
  onCancel,
}: MemberEditorProps) {
  const [draft, setDraft] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const errorId = useId();
  const set = (patch: Partial<MemberDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
    setError(null);
  };
  // A stored provider that left the registry stays selectable so the user can see and replace it.
  const known = providers.some((provider) => provider.id === draft.providerId);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const problem = validateMember(draft, providers);
    if (problem) setError(problem);
    else onSubmit(draft);
  };

  return (
    <form
      className="team-editor"
      onSubmit={submit}
      aria-label="Team member"
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.stopPropagation();
          onCancel();
        }
      }}
    >
      <fieldset className="team-editor-fields" disabled={locked}>
        <label className="field">
          Role
          <input
            className="search-input"
            value={draft.role}
            autoFocus
            placeholder="Reviewer"
            aria-describedby={error ? errorId : undefined}
            onChange={(event) => set({ role: event.target.value })}
          />
        </label>
        <label className="field">
          Provider
          <select
            className="field-select"
            value={draft.providerId}
            onChange={(event) => set({ providerId: event.target.value })}
          >
            <option value="">Choose a provider…</option>
            {known || !draft.providerId ? null : (
              <option value={draft.providerId}>{draft.providerId} (unavailable)</option>
            )}
            {providers.map((provider) => (
              <option key={provider.id} value={provider.id}>
                {provider.label}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          Model (optional)
          <input
            className="search-input"
            value={draft.model}
            onChange={(event) => set({ model: event.target.value })}
          />
        </label>
        <label className="field">
          Instructions (optional)
          <textarea
            className="task-body-input"
            value={draft.instructions}
            onChange={(event) => set({ instructions: event.target.value })}
          />
        </label>
        {error ? (
          <p className="task-error" id={errorId} role="alert">
            {error}
          </p>
        ) : null}
        <div className="team-editor-actions">
          <button type="submit" className="btn btn-primary btn-small">
            {submitLabel}
          </button>
          <button type="button" className="btn btn-small" onClick={onCancel}>
            Cancel
          </button>
        </div>
      </fieldset>
    </form>
  );
}
