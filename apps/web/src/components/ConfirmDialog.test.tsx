import { isValidElement, type ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { ConfirmDialog } from './ConfirmDialog';

// No DOM environment in this package and Radix portals render nothing on the server: read the element tree.
function texts(node: ReactNode): string[] {
  if (typeof node === 'string') return [node];
  if (Array.isArray(node)) return node.flatMap(texts);
  if (isValidElement<{ children?: ReactNode }>(node)) return texts(node.props.children);
  return [];
}

const confirmation = { title: 'Delete local:1?', message: 'It will be archived.', confirmLabel: 'Archive task' };

describe('ConfirmDialog', () => {
  it('is open while mounted, with a cancel and a labelled confirm action', () => {
    const tree = ConfirmDialog({ confirmation, onConfirm: () => undefined, onCancel: () => undefined });
    expect(tree.props.open).toBe(true);
    expect(texts(tree.props.children)).toEqual(['Delete local:1?', 'It will be archived.', 'Cancel', 'Archive task']);
  });

  it('cancels when Radix asks to close (Escape, backdrop), never when it opens', () => {
    const onCancel = vi.fn();
    const tree = ConfirmDialog({ confirmation, onConfirm: () => undefined, onCancel });
    tree.props.onOpenChange(true);
    expect(onCancel).not.toHaveBeenCalled();
    tree.props.onOpenChange(false);
    expect(onCancel).toHaveBeenCalledOnce();
  });
});
