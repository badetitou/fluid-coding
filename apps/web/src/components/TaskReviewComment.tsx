import { useState } from 'react';
import { Send } from 'lucide-react';
import { Button } from './ui/button';
import { Label } from './ui/label';
import { Textarea } from './ui/textarea';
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
      className="mt-3 grid gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        onSend(text.trim());
        setText('');
      }}
    >
      <Label className="text-sm font-semibold text-info" htmlFor="task-review-comment">
        Review comment
      </Label>
      <Textarea
        id="task-review-comment"
        className="min-h-22 resize-y leading-relaxed"
        rows={3}
        value={text}
        onChange={(event) => setText(event.target.value)}
        placeholder="Ask for a change. The agent runs again in this worktree and the task goes back to In Progress."
      />
      <Button type="submit" size="sm" className="justify-self-start" disabled={!ready}>
        <Send /> Send to agent
      </Button>
    </form>
  );
}
