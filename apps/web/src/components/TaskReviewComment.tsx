import { useState } from 'react';
import { canSendComment } from '../lib/taskComment';

interface TaskReviewCommentProps {
  onSend: (comment: string) => void;
}

/** Comment box on an in-review task: the text goes to the agent in the task's worktree. */
export function TaskReviewComment({ onSend }: TaskReviewCommentProps) {
  const [text, setText] = useState('');
  const ready = canSendComment(text);
  return (
    <form
      className="task-comment"
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        onSend(text.trim());
        setText('');
      }}
    >
      <label className="task-detail-subtitle" htmlFor="task-review-comment">
        Review comment
      </label>
      <textarea
        id="task-review-comment"
        className="task-body-input"
        rows={3}
        value={text}
        onChange={(event) => setText(event.target.value)}
        placeholder="Ask for a change. The agent runs again in this worktree and the task goes back to In Progress."
      />
      <button type="submit" className="btn btn-primary btn-small" disabled={!ready}>
        Send to agent
      </button>
    </form>
  );
}
