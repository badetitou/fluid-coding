import { useCallback, useEffect, useState, type ClipboardEvent } from 'react';
import type { AttachmentRef } from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import {
  addAttachment, cleanPath, clipboardHoldsFile, removeAttachment,
} from '../components/agent/attachmentModel';
import { errorMessage } from '../lib/agentWorkbench';
import { isNativeShell, pasteAttachments, subscribeAttachmentPaths } from '../lib/nativeShell';

export interface AttachmentsController {
  attachments: AttachmentRef[];
  busy: boolean;
  error: string | null;
  /** Resolves true when the path became a chip, so the caller can clear its input. */
  attach(path: string): Promise<boolean>;
  /** Attaches the paths the shell resolved from a pick, a drop or a paste, in order. */
  attachPaths(paths: readonly string[]): Promise<void>;
  /** Pasting a file in the composer asks the shell for its path; text pastes normally. */
  pasteAttachment(event: ClipboardEvent<HTMLTextAreaElement>): void;
  remove(id: string): void;
  clear(): void;
}

/** Chips for the message being composed; the server resolves each path to a reference. */
export function useAttachments(): AttachmentsController {
  const [attachments, setAttachments] = useState<AttachmentRef[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const attach = useCallback(async (path: string) => {
    setBusy(true);
    setError(null);
    try {
      const ref = await codingApi.attachPath(cleanPath(path));
      setAttachments((list) => addAttachment(list, ref));
      return true;
    } catch (failure) {
      setError(errorMessage(failure));
      return false;
    } finally {
      setBusy(false);
    }
  }, []);

  const attachPaths = useCallback(async (paths: readonly string[]) => {
    for (const path of paths) {
      // One rejection (a relative path, a server refusal) is already on screen; stop the batch so
      // the same message is not shown once per file.
      if (!(await attach(path))) return;
    }
  }, [attach]);

  // A file picked in the shell's panel, dropped on the window or pasted in the composer arrives here.
  useEffect(() => subscribeAttachmentPaths((paths) => { void attachPaths(paths); }), [attachPaths]);

  const pasteAttachment = useCallback((event: ClipboardEvent<HTMLTextAreaElement>) => {
    // In a browser the clipboard holds pixels with no path to reference, so the paste stays as it is.
    if (!isNativeShell() || !clipboardHoldsFile(event.clipboardData)) return;
    event.preventDefault();
    pasteAttachments();
  }, []);

  const remove = useCallback((id: string) => setAttachments((list) => removeAttachment(list, id)), []);
  const clear = useCallback(() => { setAttachments([]); setError(null); }, []);
  return { attachments, busy, error, attach, attachPaths, pasteAttachment, remove, clear };
}
