import { useEffect, useId, useState, type FormEvent } from 'react';

export interface PromptField {
  name: string;
  label: string;
  placeholder?: string;
  /** A `select` lists `options` as `[value, label]`. */
  options?: ReadonlyArray<readonly [string, string]>;
  hint?: string;
}

interface PromptDialogProps {
  title: string;
  submitLabel: string;
  fields: readonly PromptField[];
  /** Returns a message to keep the dialog open, or `null` when the values were accepted. */
  onSubmit: (values: Record<string, string>) => Promise<string | null> | string | null;
  onCancel: () => void;
}

/** A small modal form: Escape cancels, the first field has focus, a refusal is announced and kept. */
export function PromptDialog({ title, submitLabel, fields, onSubmit, onCancel }: PromptDialogProps) {
  const titleId = useId();
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onCancel();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onCancel]);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const values = Object.fromEntries(fields.map((field) => [field.name, String(data.get(field.name) ?? '').trim()]));
    setBusy(true);
    const refusal = await onSubmit(values);
    setBusy(false);
    setProblem(refusal);
  };

  return (
    <div className="confirm-backdrop" onClick={onCancel}>
      <form
        className="confirm-dialog tags-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        onClick={(event) => event.stopPropagation()}
        onSubmit={(event) => void submit(event)}
      >
        <h2 id={titleId}>{title}</h2>
        {fields.map((field, index) => (
          <label key={field.name} className="tags-field">
            {field.label}
            {field.options ? (
              <select name={field.name} autoFocus={index === 0}>
                {field.options.map(([value, label]) => (
                  <option key={value} value={value}>
                    {label}
                  </option>
                ))}
              </select>
            ) : (
              <input type="text" name={field.name} placeholder={field.placeholder} autoFocus={index === 0} autoComplete="off" />
            )}
            {field.hint ? <span className="tags-hint">{field.hint}</span> : null}
          </label>
        ))}
        {problem ? (
          <p className="tags-error" role="alert">
            {problem}
          </p>
        ) : null}
        <div className="confirm-actions">
          <button type="button" className="btn btn-small" onClick={onCancel}>
            Cancel
          </button>
          <button type="submit" className="btn btn-small btn-primary" disabled={busy}>
            {submitLabel}
          </button>
        </div>
      </form>
    </div>
  );
}
