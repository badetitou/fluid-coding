import { describe, expect, it } from 'vitest';
import { dockFrame, siblingsOutside } from './dockFrame';

describe('dockFrame', () => {
  it('follows the visual viewport and detects the keyboard', () => {
    expect(dockFrame({ height: 460, offsetTop: 0 }, 812)).toEqual({ top: 0, height: 460, keyboardOpen: true });
  });

  it('does not treat a collapsing URL bar as a keyboard', () => {
    expect(dockFrame({ height: 780, offsetTop: 0 }, 812)?.keyboardOpen).toBe(false);
  });

  it('keeps the sheet under the iOS scroll offset', () => {
    expect(dockFrame({ height: 400, offsetTop: 120.4 }, 812)).toEqual({ top: 120, height: 400, keyboardOpen: true });
  });

  it('ignores a pinch-zoomed viewport', () => {
    expect(dockFrame({ height: 300, offsetTop: 40, scale: 2 }, 812)).toBeNull();
    expect(dockFrame({ height: 460, offsetTop: 0, scale: 1 }, 812)?.keyboardOpen).toBe(true);
  });

  it('returns null for missing or broken viewports', () => {
    expect(dockFrame(null, 812)).toBeNull();
    expect(dockFrame({ height: 0, offsetTop: 0 }, 812)).toBeNull();
    expect(dockFrame({ height: Number.NaN, offsetTop: 0 }, 812)).toBeNull();
  });
});

describe('siblingsOutside', () => {
  interface Node { id: string; parentElement: Node | null; children: Node[] }
  const node = (id: string, parent: Node | null): Node => {
    const made: Node = { id, parentElement: parent, children: [] };
    parent?.children.push(made);
    return made;
  };

  it('lists the siblings of every ancestor branch up to the root', () => {
    const root = node('r', null);
    node('h', root);
    const main = node('m', root);
    const body = node('b', main);
    node('c', body);
    const dock = node('d', body);
    node('f', main);
    expect(siblingsOutside(dock, root).map((n) => n.id).sort()).toEqual(['c', 'f', 'h']);
  });
});
