import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { AnnotationsView } from './AnnotationsView';
import { FindingsView } from './FindingsView';
import { GroupsView } from './GroupsView';
import { describeReviewShape, segments } from './shapes';

// The shared fixture of the display shapes (the contracts and Rust tests read the same cases).
const fixture = JSON.parse(
  readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../../fixtures/contracts/plugin-result-views.json'), 'utf8'),
) as { cases: { name: string; shape: string; data: unknown }[] };

const data = (name: string): unknown => fixture.cases.find((item) => item.name === name)?.data;

describe('describeReviewShape on the shared fixture', () => {
  it('describes each valid review case as its shape and leaves the rest to the JSON tree', () => {
    for (const { name, shape, data: value } of fixture.cases) {
      const display = describeReviewShape(value);
      const review = ['groups', 'annotations', 'findings'].includes(shape);
      expect(display?.kind ?? null, name).toBe(review ? shape : null);
    }
  });
});

describe('groups', () => {
  it('rolls progress up as text a screen reader gets, and as bar segments', () => {
    const display = describeReviewShape(data('groups with progress'));
    expect(display?.kind).toBe('groups');
    if (display?.kind !== 'groups') return;
    expect(display.progress?.text).toBe(
      '4 files: 2 viewed, 1 skimmed, 1 unviewed; 11 entities: 6 viewed, 3 skimmed, 2 unviewed',
    );
    expect(segments(display.progress!.files).map((s) => s.percent)).toEqual([50, 25, 0, 25]);
    const html = renderToStaticMarkup(<GroupsView display={display} />);
    expect(html).toContain('aria-label="4 files: 2 viewed');
    expect(html).toContain('aria-expanded="false"');
  });

  it('lists delete-only files and counts changed files in no cell', () => {
    const display = describeReviewShape(data('groups from change shape with delete-only files'));
    const html = renderToStaticMarkup(<GroupsView display={display as never} />);
    expect(html).toContain('src/old/store.ts');
    expect(html).toContain('1 changed files hold no placed entity');
  });

  it('draws no progress without review state', () => {
    const display = describeReviewShape(data('groups without review state have no progress at any level'));
    expect(display?.kind === 'groups' && display.progress).toBeNull();
    expect(renderToStaticMarkup(<GroupsView display={display as never} />)).not.toContain('pr-bar');
  });

  it('says none found with the scope for an empty change', () => {
    const display = describeReviewShape(data('groups of an empty change'));
    const html = renderToStaticMarkup(<GroupsView display={display as never} />);
    expect(html).toContain('none found (changed entities against main: none found)');
  });
});

describe('annotations', () => {
  it('flags approximate chips and draws a fold of low confidence open', () => {
    const answer = structuredClone(data('annotations with a chip and a fold')) as { annotations: { confidence: string }[] };
    const display = describeReviewShape(answer);
    if (display?.kind !== 'annotations') throw new Error('annotations expected');
    expect(display.rows[0]).toMatchObject({ kind: 'chip', approximate: true, open: false, where: 'new 31' });
    expect(display.rows[1]).toMatchObject({ kind: 'fold', open: false, where: 'new 10-24' });
    answer.annotations[1]!.confidence = 'likely';
    const open = describeReviewShape(answer);
    expect(open?.kind === 'annotations' && open.rows[1]?.open).toBe(true);
    expect(renderToStaticMarkup(<AnnotationsView display={display} />)).toContain('approximate');
  });

  it('says none found with the scope, never none', () => {
    const display = describeReviewShape(data('annotations none found'));
    const html = renderToStaticMarkup(<AnnotationsView display={display as never} />);
    expect(html).toContain('none found (callers within 3 hops, name-matched edges included)');
  });

  it('cuts at the per-file limit and counts what it left out', () => {
    const annotations = Array.from({ length: 250 }, (_, line) => ({
      id: `a${line}`, path: 'a.ts', side: 'new', line, kind: 'chip', label: 'x', confidence: 'low', approximate: true, source: 's',
    }));
    const display = describeReviewShape({ view: 'annotations', scope: 's', annotations, shown: 250, total: 250 });
    expect(display?.kind === 'annotations' && display.rows.length).toBe(200);
    expect(display?.kind === 'annotations' && display.note).toBe('Showing the first 200 of 250 annotations.');
  });
});

describe('findings', () => {
  it('always shows the state and the rule summary, and prints N of M', () => {
    const display = describeReviewShape(data('findings with one verified finding'));
    if (display?.kind !== 'findings') throw new Error('findings expected');
    expect(display.note).toBe('Showing the first 1 of 38 findings.');
    expect(display.rules[0]).toEqual({ rule: 'agent.correctness', text: '1 of 12' });
    const html = renderToStaticMarkup(<FindingsView display={display} />);
    expect(html).toContain('verified');
    expect(html).toContain('Behaviour differs from the stated intent of the change');
  });

  it('collapses findings that share a repeat key', () => {
    const base = (data('findings with one verified finding') as { findings: object[] }).findings[0]!;
    const findings = [0, 1, 2].map((n) => ({ ...base, id: `f${n}`, line: n }));
    const display = describeReviewShape({
      view: 'findings', scope: 's', findings, shown: 3, total: 3, rules: [{ rule: 'agent.correctness', shown: 3, total: 3 }],
    });
    expect(display?.kind === 'findings' && display.rows).toHaveLength(1);
    expect(display?.kind === 'findings' && display.rows[0]?.repeats).toBe(3);
  });

  it('keeps the word unverified for a model claim', () => {
    const base = (data('findings with one verified finding') as { findings: object[] }).findings[0]!;
    const display = describeReviewShape({
      view: 'findings', scope: 's', findings: [{ ...base, state: 'unverified' }], shown: 1, total: 1, rules: [],
    });
    expect(renderToStaticMarkup(<FindingsView display={display as never} />)).toContain('unverified');
  });

  it('says none found with the scope', () => {
    const display = describeReviewShape(data('findings none found'));
    const html = renderToStaticMarkup(<FindingsView display={display as never} />);
    expect(html).toContain('none found (3 rules, none matched)');
  });
});
