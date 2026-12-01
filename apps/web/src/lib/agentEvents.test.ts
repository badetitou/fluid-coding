import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  announceConversationHandoff,
  conversationHandoffEvent,
  takePendingConversationHandoff,
  type ConversationHandoff,
} from './agentEvents';

describe('conversation handoff', () => {
  afterEach(() => {
    takePendingConversationHandoff();
    vi.unstubAllGlobals();
  });

  it('keeps the opened conversation id until a dock that was not mounted takes it', () => {
    const shell = new EventTarget();
    vi.stubGlobal('window', shell);
    const events: ConversationHandoff[] = [];
    const onHandoff = (event: Event): void => {
      events.push((event as CustomEvent<ConversationHandoff>).detail);
    };
    shell.addEventListener(conversationHandoffEvent, onHandoff);
    try {
      announceConversationHandoff({ conversationId: 'chat-9' });
      // The shell hears the handoff and opens the dock, but no dock has consumed it yet.
      expect(events).toEqual([{ conversationId: 'chat-9' }]);
      expect(takePendingConversationHandoff()).toEqual({ conversationId: 'chat-9' });
      expect(takePendingConversationHandoff()).toBeNull();
    } finally {
      shell.removeEventListener(conversationHandoffEvent, onHandoff);
    }
  });
});

import { announceShowChanges, takePendingShowChanges } from './agentEvents';
import { expect as e3, it as i3, vi as vi3 } from 'vitest';

i3('keeps a Changes request until the dock takes it, once', () => {
  vi3.stubGlobal('window', new EventTarget());
  announceShowChanges();
  e3(takePendingShowChanges()).toBe(true);
  e3(takePendingShowChanges()).toBe(false);
});
