// @vitest-environment jsdom
import { useRef } from 'react';
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useConversationLanding } from './useConversationLanding';

// Jsdom has no layout: every element gets a scroll height from `layout.height` and a top from its data-offset.
const layout = { height: 200 };
const tops = new WeakMap<HTMLElement, number>();
const descriptors = {
  scrollHeight: { configurable: true, get: () => layout.height },
  clientHeight: { configurable: true, get: () => 200 },
  scrollTop: {
    configurable: true,
    get(this: HTMLElement) { return tops.get(this) ?? 0; },
    set(this: HTMLElement, value: number) { tops.set(this, value); },
  },
  getBoundingClientRect: {
    configurable: true,
    // A message sits at its offset in the content, so its viewport top moves with the container's scroll.
    value(this: HTMLElement) {
      const scrolled = this.parentElement ? (tops.get(this.parentElement) ?? 0) : 0;
      return { top: Number(this.dataset.offset ?? 0) - scrolled } as DOMRect;
    },
  },
};
const originals = Object.fromEntries(Object.keys(descriptors).map((key) =>
  [key, Object.getOwnPropertyDescriptor(HTMLElement.prototype, key)]));

beforeEach(() => {
  Object.entries(descriptors).forEach(([key, descriptor]) => Object.defineProperty(HTMLElement.prototype, key, descriptor));
  layout.height = 200;
});
afterEach(() => {
  cleanup();
  Object.entries(originals).forEach(([key, descriptor]) => {
    if (descriptor) Object.defineProperty(HTMLElement.prototype, key, descriptor);
  });
});

function Conversation({ session, linked, messages }: { session: string; linked: string | null; messages: string[] }) {
  const scroller = useRef<HTMLDivElement>(null);
  useConversationLanding(scroller, session, linked);
  return (
    <div ref={scroller} data-testid="scroller">
      {messages.map((key) => <p key={key} data-message-key={key} data-offset={key === 'turn-1' ? 400 : 0}>{key}</p>)}
    </div>
  );
}

const scroller = (container: HTMLElement) => container.querySelector<HTMLElement>('[data-testid="scroller"]')!;
const settle = () => act(async () => { await new Promise((resolve) => setTimeout(resolve, 0)); });

describe('useConversationLanding', () => {
  it('lands on the newest message when the chat opens', () => {
    layout.height = 1000;
    const { container } = render(<Conversation session="a" linked={null} messages={['turn-0', 'turn-1']} />);
    expect(scroller(container).scrollTop).toBe(1000);
  });

  it('settles on the newest message when messages finish loading after the chat opens', async () => {
    const { container, rerender } = render(<Conversation session="a" linked={null} messages={[]} />);
    layout.height = 1000;
    rerender(<Conversation session="a" linked={null} messages={['turn-0', 'turn-1']} />);
    await settle();
    expect(scroller(container).scrollTop).toBe(1000);
  });

  it('lands on the linked message instead of the bottom', () => {
    layout.height = 1000;
    const { container } = render(<Conversation session="a" linked="turn-1" messages={['turn-0', 'turn-1', 'turn-2']} />);
    expect(scroller(container).scrollTop).toBe(400);
  });

  it('keeps the view on the linked message when it arrives after the chat opens', async () => {
    const { container, rerender } = render(<Conversation session="a" linked="turn-1" messages={[]} />);
    layout.height = 1000;
    rerender(<Conversation session="a" linked="turn-1" messages={['turn-0', 'turn-1']} />);
    await settle();
    expect(scroller(container).scrollTop).toBe(400);
  });

  it('does not jump away once the user has scrolled', async () => {
    layout.height = 1000;
    const { container, rerender } = render(<Conversation session="a" linked={null} messages={['turn-0']} />);
    fireEvent.wheel(scroller(container));
    scroller(container).scrollTop = 0;
    fireEvent.scroll(scroller(container));
    layout.height = 1500;
    rerender(<Conversation session="a" linked={null} messages={['turn-0', 'turn-1']} />);
    await settle();
    expect(scroller(container).scrollTop).toBe(0);
  });

  it('follows new messages only while the user is at the bottom', async () => {
    layout.height = 1000;
    const { container, rerender } = render(<Conversation session="a" linked={null} messages={['turn-0']} />);
    fireEvent.wheel(scroller(container));
    fireEvent.scroll(scroller(container));
    layout.height = 1300;
    rerender(<Conversation session="a" linked={null} messages={['turn-0', 'turn-1']} />);
    await settle();
    expect(scroller(container).scrollTop).toBe(1300);
  });

  it('lands again when another conversation opens', () => {
    layout.height = 1000;
    const { container, rerender } = render(<Conversation session="a" linked={null} messages={['turn-0']} />);
    scroller(container).scrollTop = 0;
    rerender(<Conversation session="b" linked={null} messages={['turn-0']} />);
    expect(scroller(container).scrollTop).toBe(1000);
  });
});

describe('useConversationLanding cleanup', () => {
  it('stops observing when unmounted', () => {
    const disconnect = vi.fn();
    const original = globalThis.MutationObserver;
    globalThis.MutationObserver = class {
      observe() { /* noop */ }
      disconnect = disconnect;
    } as unknown as typeof MutationObserver;
    try {
      const { unmount } = render(<Conversation session="a" linked={null} messages={[]} />);
      unmount();
      expect(disconnect).toHaveBeenCalled();
    } finally {
      globalThis.MutationObserver = original;
    }
  });
});
