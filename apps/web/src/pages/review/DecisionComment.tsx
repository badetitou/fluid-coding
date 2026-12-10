import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { canSendComment } from '../../lib/taskComment';

interface DecisionCommentProps {
  sending: boolean;
  disabled: boolean;
  onSend(text: string): Promise<unknown>;
  onCancel(): void;
}

/** The comment form of the decision bar: the text re-runs the agent in the task's worktree. */
export function DecisionComment({ sending, disabled, onSend, onCancel }: DecisionCommentProps) {
  const [text, setText] = useState('');
  return (
    <form
      className="grid gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        if (!canSendComment(text)) return;
        void onSend(text.trim()).then(() => setText(''));
      }}
    >
      <Label htmlFor="decision-comment">Comment for the agent</Label>
      <Textarea
        id="decision-comment"
        className="min-h-22 resize-y"
        rows={3}
        autoFocus
        value={text}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Escape') onCancel();
        }}
        placeholder="Ask for a change. The agent runs again in this worktree and the task goes back to In Progress."
      />
      <div className="flex gap-2 max-[720px]:flex-col">
        <Button type="submit" size="sm" disabled={disabled || !canSendComment(text)}>
          {sending ? 'Sending…' : 'Send to agent'}
        </Button>
        <Button type="button" variant="outline" size="sm" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
