import { useCallback, useState } from 'react';
import type { AttachmentRef } from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { addAttachment, removeAttachment } from '../components/agent/attachmentModel';
import { errorMessage } from '../lib/agentWorkbench';

export interface AttachmentsController {
  attachments: AttachmentRef[];
  busy: boolean;
  error: string | null;
  /** Opens the native file picker and attaches the chosen file. A cancel changes nothing and shows no error. */
  pick(): Promise<void>;
  remove(id: string): void;
  clear(): void;
}

/** Chips for the message being composed; the server resolves the picked file to a reference. */
export function useAttachments(): AttachmentsController {
  const [attachments, setAttachments] = useState<AttachmentRef[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const pick = useCallback(async () => {
    setBusy(true);
    try {
      const path = await codingApi.pickAttachment();
      if (path === null) return;
      setError(null);
      const ref = await codingApi.attachPath(path);
      setAttachments((list) => addAttachment(list, ref));
    } catch (failure) {
      setError(errorMessage(failure));
    } finally {
      setBusy(false);
    }
  }, []);
  const remove = useCallback((id: string) => setAttachments((list) => removeAttachment(list, id)), []);
  const clear = useCallback(() => { setAttachments([]); setError(null); }, []);
  return { attachments, busy, error, pick, remove, clear };
}
