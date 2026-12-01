import { useState } from 'react';
import { taskDraftSourceSchema, type TaskDraft, type TaskDraftSource } from '@fluid-coding/contracts';

interface TaskCreateFormProps {
  onSubmit: (draft: TaskDraft) => void;
  onCancel: () => void;
}

const targets: Array<{ value: TaskDraftSource; label: string }> = [
  { value: 'auto', label: 'Auto — connected forge, else local' },
  { value: 'local', label: 'Local kanban' },
  { value: 'github', label: 'GitHub' },
  { value: 'gitlab', label: 'GitLab' },
];

export function TaskCreateForm({ onSubmit, onCancel }: TaskCreateFormProps) {
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('## Context\n\n## Acceptance criteria\n- [ ] \n\n## Out of scope\n');
  const [source, setSource] = useState<TaskDraftSource>('auto');
  return (
    <form
      className="task-create panel"
      onSubmit={(event) => {
        event.preventDefault();
        if (title.trim()) onSubmit({ title: title.trim(), body, source, labels: [] });
      }}
    >
      <div className="panel-head">
        <h2 className="panel-title">Write an issue</h2>
      </div>
      <div className="panel-body">
        <label className="field">
          <span>Outcome</span>
          <input
            className="search-input"
            value={title}
            onChange={(event) => setTitle(event.target.value)}
            placeholder="Small, reviewable outcome"
            autoFocus
          />
        </label>
        <label className="field">
          <span>Target</span>
          <select
            className="search-input"
            value={source}
            onChange={(event) => setSource(taskDraftSourceSchema.parse(event.target.value))}
          >
            {targets.map((target) => (
              <option key={target.value} value={target.value}>
                {target.label}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>Body</span>
          <textarea
            className="task-body-input"
            value={body}
            onChange={(event) => setBody(event.target.value)}
            rows={7}
          />
        </label>
      </div>
      <div className="panel-actions">
        <button type="button" className="btn btn-small" onClick={onCancel}>
          Cancel
        </button>
        <button type="submit" className="btn btn-primary btn-small" disabled={!title.trim()}>
          Create
        </button>
      </div>
    </form>
  );
}
