import { useCallback, useState } from 'react';
import type { AttachmentRef } from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { addAttachment, cleanPath, removeAttachment } from '../components/agent/attachmentModel';
import { errorMessage } from '../lib/agentWorkbench';

export interface AttachmentsController {
  attachments: AttachmentRef[];
  busy: boolean;
  error: string | null;
  /** Resolves true when the path became a chip, so the caller can clear its input. */
  attach(path: string): Promise<boolean>;
  remove(id: string): void;
  clear(): void;
}

/** Chips for the message being composed; the server resolves each pasted path to a reference. */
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
  const remove = useCallback((id: string) => setAttachments((list) => removeAttachment(list, id)), []);
  const clear = useCallback(() => { setAttachments([]); setError(null); }, []);
  return { attachments, busy, error, attach, remove, clear };
}
