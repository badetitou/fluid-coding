import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { TagRef } from '@fluid-coding/contracts';
import { BadgeOverlay } from './BadgeOverlay';
import { EntityList } from './EntityList';
import { MapNotice } from './MapNotice';
import { MapPanel } from './MapPanel';
import { MapToolbar } from './MapToolbar';
import { TagBadge } from './TagBadge';
import { MapKeys, TagLegend } from './TagLegend';
import type { MapData, MapNode } from './model';

// No DOM environment in this package: static markup covers what each state renders; the logic that drives
// interaction (selection, stepping, requests, layout) is tested in model.test.ts and layout.test.ts.

const noop = () => undefined;
const tag = (tagId: string, origin: TagRef['origin'] = 'own'): TagRef => ({ tagId, conceptId: 'crate', origin });
const node = (key: string, extra: Partial<MapNode> = {}): MapNode => ({
  key,
  name: key,
  kind: 'module',
  tags: [],
  expandable: false,
  changed: false,
  changedCount: 0,
  size: 1,
  ...extra,
});
const map: MapData = {
  mode: 'containment',
  nodes: [
    node('crate:core', { kind: 'crate', size: 3, tags: [tag('crate:core')], changed: true, changedCount: 2 }),
    node('entity.rs', { parent: 'crate:core', size: 2, expandable: true, tags: [tag('crate:core', 'inherited')], changedCount: 2, changed: true }),
    node('crate:app', { kind: 'crate', expandable: true, size: 4 }),
  ],
  edges: [],
  roots: [],
  changedRoots: [],
  capped: false,
};

describe('MapToolbar', () => {
  const html = (disabled: boolean) =>
    renderToStaticMarkup(
      <MapToolbar seed="all" mode="containment" showChanges={false} disabled={disabled} onSeed={noop} onMode={noop} onChanges={noop} />,
    );

  it('offers the three seeds, the change toggle and both groupings, containment pressed', () => {
    const out = html(false);
    expect(out).toContain('All workspace crates');
    expect(out).toContain('Changed in current diff');
    expect(out).toContain('No seed');
    expect(out).toContain('Show changes');
    expect(out).toMatch(/aria-pressed="true"[^>]*>Group by containment/);
    expect(out).toMatch(/aria-pressed="false"[^>]*>Group by tag/);
  });

  it('has none of the controls the map does not have', () => {
    for (const word of ['Freeze', 'Highlight', 'Follow', 'Bus', 'Propagate', 'Export']) {
      expect(html(false)).not.toContain(word);
    }
  });

  it('disables every control while the first answer is awaited', () => {
    expect(html(true).match(/disabled=""/g)?.length).toBe(4);
  });
});

describe('MapPanel', () => {
  it('is a placeholder that says nothing is selected', () => {
    const out = renderToStaticMarkup(<MapPanel node={null} />);
    expect(out).toContain('Placeholder');
    expect(out).toContain('Nothing selected');
    expect(out).toContain('aria-live="polite"');
  });

  it('shows key, kind, file and every tag with its origin in words', () => {
    const selected = node('model rust . . src/`a.rs`/', {
      name: 'a.rs',
      file: 'src/a.rs',
      tags: [tag('crate:core'), tag('layer:domain', 'inherited')],
    });
    const out = renderToStaticMarkup(<MapPanel node={selected} />);
    for (const text of ['Key', 'Kind', 'File', 'src/a.rs', 'core', 'own, own', 'domain', 'inherited']) {
      expect(out).toContain(text);
    }
  });

  it('keeps a very long name wrapping rather than overflowing', () => {
    const long = 'IncrementalSpeculativeModelBuilderWithRollback'.repeat(3);
    expect(renderToStaticMarkup(<MapPanel node={node('k', { name: long })} />)).toContain(long);
  });
});

describe('TagBadge', () => {
  it('names the tags in words, drawn as one circle for a single tag', () => {
    const out = renderToStaticMarkup(<TagBadge tags={[tag('crate:core')]} />);
    expect(out).toContain('aria-label="core (own)"');
    expect(out).toContain('<circle');
    expect(out).not.toContain('<path');
  });

  it('draws a hollow ring for an inherited tag', () => {
    expect(renderToStaticMarkup(<TagBadge tags={[tag('crate:core', 'inherited')]} />)).toContain('fill="var(--bg-2)"');
  });

  it('draws at most three slices and counts the rest as +N', () => {
    const tags = ['a', 'b', 'c', 'd', 'e'].map((id) => tag(`x:${id}`));
    const out = renderToStaticMarkup(<TagBadge tags={tags} />);
    expect(out.match(/<path/g)).toHaveLength(3);
    expect(out).toContain('+2');
  });
});

describe('EntityList', () => {
  const list = (selected: string | null, showChanges: boolean) =>
    renderToStaticMarkup(<EntityList map={map} selected={selected} showChanges={showChanges} onSelect={noop} onToggle={noop} />);

  it('is a tree with levels, and a toggle that says what it will do', () => {
    const out = list(null, false);
    expect(out).toContain('role="tree"');
    expect(out).toContain('aria-level="2"');
    expect(out).toContain('aria-label="Collapse crate:core"');
    expect(out).toContain('aria-label="Expand entity.rs"');
  });

  it('marks the selected row and prints changes in words when they are shown', () => {
    expect(list('crate:app', false)).toContain('aria-current="true"');
    expect(list(null, true)).toContain('Δ 2');
    expect(list(null, false)).not.toContain('Δ');
  });

  it('answers an empty map with a hint, not an empty tree', () => {
    const empty = renderToStaticMarkup(<EntityList map={{ ...map, nodes: [] }} selected={null} showChanges={false} onSelect={noop} onToggle={noop} />);
    expect(empty).toContain('No entities. Choose a seed.');
  });
});

describe('MapNotice', () => {
  const notice = (resource: Parameters<typeof MapNotice>[0]['resource'], seed: 'all' | 'changed' | 'none' = 'none') =>
    renderToStaticMarkup(<MapNotice resource={resource} seed={seed} onRetry={noop} onSeedAll={noop} />);

  it('offers the default seed when there is none', () => {
    expect(notice({ phase: 'idle' })).toContain('No seed selected');
    expect(notice({ phase: 'idle' })).toContain('Seed with all workspace crates');
  });

  it('says nothing changed rather than that no seed was picked', () => {
    expect(notice({ phase: 'idle' }, 'changed')).toContain('Nothing changed');
  });

  it('announces loading and indexing politely, with the attempt count', () => {
    expect(notice({ phase: 'loading' })).toContain('role="status"');
    const indexing = notice({ phase: 'indexing', attempt: 2 });
    expect(indexing).toContain('Building the project Model');
    expect(indexing).toContain('Checked 3 times');
  });

  it('shows a failure and a transport error as alerts with a retry', () => {
    const failed = notice({ phase: 'failed', code: 'tags_map_stopped', message: 'it stopped' });
    expect(failed).toContain('role="alert"');
    expect(failed).toContain('tags_map_stopped: it stopped');
    expect(failed).toContain('Retry');
    expect(notice({ phase: 'error', message: '503 Service Unavailable' })).toContain('503 Service Unavailable');
  });
});

describe('overlay, legend and keys', () => {
  it('puts a badge on a tagged box and a Δ N changed chip on a collapsed changed container only with changes on', () => {
    const collapsed = node('c', { expandable: true, size: 5, changed: true, changedCount: 3, tags: [tag('crate:c')] });
    const draw = (showChanges: boolean) =>
      renderToStaticMarkup(<BadgeOverlay nodes={[collapsed]} tagMode={false} showChanges={showChanges} innerRef={{ current: null }} />);
    expect(draw(true)).toContain('Δ 3 changed');
    expect(draw(true)).toContain('data-kind="badge"');
    expect(draw(false)).not.toContain('Δ');
    expect(draw(true)).toContain('aria-hidden="true"');
  });

  it('lists each tag with its count in words', () => {
    const out = renderToStaticMarkup(<TagLegend entries={[{ tagId: 'crate:core', label: 'core', count: 3 }]} />);
    expect(out).toContain('core');
    expect(out).toContain('3 boxes');
    expect(renderToStaticMarkup(<TagLegend entries={[]} />)).toBe('');
  });

  it('explains every mark in words so none is colour only', () => {
    const out = renderToStaticMarkup(<MapKeys />);
    for (const word of ['Dashed', 'Δ', 'Patterned', 'Hollow ring', 'Faint edge', 'Line width']) {
      expect(out).toContain(word);
    }
  });
});
