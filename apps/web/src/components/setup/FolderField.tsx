import { useEffect, useRef, type ClipboardEvent, type DragEvent } from 'react';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Note } from './Field';
import { normalizeFolder, pathFromDrop, type FolderPhase } from '../../lib/setupFolder';
import { looksLikeRemoteUrl } from '../../lib/setupRemote';

interface FolderFieldProps {
  value: string;
  phase: FolderPhase;
  onChange(value: string): void;
  /** Runs detection for the current value (Enter, blur, drop). */
  onDetect(value?: string): void;
  /** A pasted or dropped GitHub URL opens the remote Pharo flow, never the folder scanner. */
  onRemoteUrl(url: string): void;
}

const alertId = 'setup-folder-alert';

export function FolderField({ value, phase, onChange, onDetect, onRemoteUrl }: FolderFieldProps) {
  const alertRef = useRef<HTMLParagraphElement>(null);
  const failed = phase.kind === 'notFound' || phase.kind === 'failed';

  // Only an explicit Enter moves focus to the alert; a blur-triggered check must not steal it.
  const submitted = useRef(false);
  useEffect(() => {
    if (!failed || !submitted.current) return;
    submitted.current = false;
    alertRef.current?.focus();
  }, [failed, phase]);

  const onPaste = (event: ClipboardEvent<HTMLInputElement>) => {
    const text = event.clipboardData.getData('text');
    const cleaned = normalizeFolder(text);
    if (looksLikeRemoteUrl(text)) {
      event.preventDefault();
      onRemoteUrl(text.trim());
      return;
    }
    if (cleaned === text) return;
    event.preventDefault();
    onChange(cleaned);
  };

  const onDrop = (event: DragEvent<HTMLFormElement>) => {
    event.preventDefault();
    const dropped = pathFromDrop(
      event.dataTransfer.getData('text/uri-list') || event.dataTransfer.getData('text/plain'),
    );
    if (!dropped) return;
    if (looksLikeRemoteUrl(dropped)) {
      onRemoteUrl(dropped);
      return;
    }
    onChange(dropped);
    onDetect(dropped);
  };

  return (
    <form
      className="flex min-w-0 flex-col gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        submitted.current = true;
        onDetect();
      }}
      onDragOver={(event) => event.preventDefault()}
      onDrop={onDrop}
    >
      <Label htmlFor="setup-folder-input" className="text-muted-foreground">
        Project folder or GitHub URL
      </Label>
      <Input
        id="setup-folder-input"
        value={value}
        placeholder="~/dev/my-project or https://github.com/owner/repo.git"
        autoComplete="off"
        spellCheck={false}
        aria-invalid={failed}
        aria-describedby={failed ? alertId : undefined}
        onChange={(event) => {
          submitted.current = false;
          onChange(event.target.value);
        }}
        onPaste={onPaste}
        onBlur={() => onDetect()}
      />
      {phase.kind === 'detecting' ? (
        <Note>
          <span role="status">Looking at the folder…</span>
        </Note>
      ) : (
        <Note>
          Paste a folder or a remote Pharo URL, then press Enter. Nothing is written until you create
          the project.
        </Note>
      )}
      {failed ? (
        <p id={alertId} ref={alertRef} tabIndex={-1} className="rounded-md border border-destructive/45 bg-destructive/15 px-3 py-2 text-sm text-destructive outline-none [overflow-wrap:anywhere] focus-visible:ring-[3px] focus-visible:ring-ring/50" role="alert">
          {phase.message}
        </p>
      ) : null}
    </form>
  );
}
