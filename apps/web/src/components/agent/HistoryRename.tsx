import { useState } from 'react';
import { Input } from '@/components/ui/input';

interface HistoryRenameProps {
  initialTitle: string;
  onSubmit(title: string): void;
  onCancel(): void;
}

/** Inline title editor for one row: Enter saves a non-blank title, Escape or leaving the field cancels. */
export function HistoryRename({ initialTitle, onSubmit, onCancel }: HistoryRenameProps) {
  const [title, setTitle] = useState(initialTitle);
  return (
    <form className="flex flex-1 py-1" onSubmit={(event) => {
      event.preventDefault();
      if (title.trim()) onSubmit(title.trim());
      else onCancel();
    }}>
      <Input aria-label="Conversation title" autoFocus value={title} className="h-8 text-sm"
        onChange={(event) => setTitle(event.target.value)}
        onBlur={onCancel}
        onKeyDown={(event) => { if (event.key === 'Escape') onCancel(); }} />
    </form>
  );
}
