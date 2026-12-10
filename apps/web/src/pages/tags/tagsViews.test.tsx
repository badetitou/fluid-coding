import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { Tag, TagProviderStatus, TagReport } from '@fluid-coding/contracts';
import { TagBadge } from '../../components/TagBadge';
import { ConceptNav } from './ConceptNav';
import { EditorPane, type EditorData } from './EditorPane';
import { PreviewPane } from './PreviewPane';
import { ProviderPanel } from './ProviderPanel';
import { RuleRow } from './RuleRow';
import type { ConceptView } from './model';

const noop = () => undefined;
const tag: Tag = {
  id: 'domain',
  conceptId: 'layer',
  name: 'Domain',
  color: 'domain',
  pattern: 2,
  description: '',
  rules: [],
  generated: false,
};
const view: ConceptView = {
  concept: { id: 'layer', name: 'Layer', description: '', scope: ['crate'], mode: 'exclusive' },
  tags: [tag],
  provided: false,
};
const provider = (state: TagProviderStatus['state'], extra: Partial<TagProviderStatus> = {}): TagProviderStatus => ({
  id: 'p',
  label: 'Analysis plugin',
  enabled: state !== 'disabled',
  state,
  computedAt: 940,
  error: null,
  entityCount: 4,
  ...extra,
});
const report: TagReport = {
  concepts: [
    {
      conceptId: 'layer',
      inScope: 10,
      tags: [{ tagId: 'domain', carriers: 6, own: 1, inherited: 5, manual: 1 }],
      conflicts: [{ entity: 'core', conceptId: 'layer', tagIds: ['domain', 'domain'] }],
      unmatched: 4,
      unmatchedSample: ['cli'],
    },
  ],
  rules: [],
  orphans: [{ tagId: 'domain', entity: 'gone' }],
};
const actions = { retry: noop, cleanOrphans: noop, closeRule: noop };
const pane = (reportState: Parameters<typeof PreviewPane>[0]['report'], rule: Parameters<typeof PreviewPane>[0]['rule'] = { status: 'idle' }) =>
  renderToStaticMarkup(
    <PreviewPane view={view} tag={tag} report={reportState} rule={rule} provider={undefined} dirty={false} actions={actions} />,
  );

describe('tag badge', () => {
  it('draws an owned tag filled and an inherited one hollow, with its name in words', () => {
    const own = renderToStaticMarkup(<TagBadge tag={tag} origin="rule" />);
    const inherited = renderToStaticMarkup(<TagBadge tag={tag} origin="inherited" />);
    expect(own).toContain('url(#tag-pattern-');
    expect(inherited).not.toContain('url(#tag-pattern-');
    expect(inherited).toContain('inherited from a container');
    expect(own).toContain('Domain');
  });
});

describe('concept list', () => {
  it('marks the open concept, lists tags as buttons and offers new tags and concepts', () => {
    const markup = renderToStaticMarkup(
      <ConceptNav views={[view]} selection={{ conceptId: 'layer', tagId: null }} report={report} onSelect={noop} onAddTag={noop} onAddConcept={noop} />,
    );
    expect(markup).toContain('aria-current="true"');
    expect(markup).toContain('aria-label="Tag concepts and tags"');
    expect(markup).toContain('+ Tag in Layer');
    expect(markup).toContain('+ New concept');
    expect(markup).toContain('manual');
    expect(markup).toContain('· 6');
  });
});

describe('providers', () => {
  const render = (providers: TagProviderStatus[]) =>
    renderToStaticMarkup(
      <ProviderPanel providers={providers} consumers={[{ id: 'structure', label: 'Structure', enabled: true }]} busyId={null} now={1000} onToggle={noop} onRecompute={noop} />,
    );

  it('says a failed provider is stale and leaves other concepts alone', () => {
    const markup = render([provider('failed', { error: 'timed out' })]);
    expect(markup).toContain('Failed, tags are stale');
    expect(markup).toContain('timed out');
    expect(markup).toContain('role="alert"');
    expect(markup).toContain('Last computed 1 minute ago');
  });

  it('disables recompute for a disabled provider and lists the consumers', () => {
    const markup = render([provider('disabled')]);
    expect(markup).toMatch(/<button[^>]*disabled=""[^>]*>Recompute now/);
    expect(markup).toContain('Structure');
  });

  it('explains how to provide tags when no plugin does', () => {
    expect(render([])).toContain('tags.provide');
  });
});

describe('rule row', () => {
  const rule = { id: 'r1', enabled: true, spec: { type: 'name', pattern: '(' } } as const;
  const ruleActions = { change: noop, toggle: noop, move: noop, remove: noop, preview: noop };
  const render = (extra: Partial<Parameters<typeof RuleRow>[0]> = {}) =>
    renderToStaticMarkup(
      <ul>
        <RuleRow rule={rule} index={0} count={2} outcome={undefined} problems={[]} pressed={false} actions={ruleActions} {...extra} />
      </ul>,
    );

  it('marks an invalid value, describes the problem and disables the move that cannot happen', () => {
    const markup = render({ problems: [{ code: 'invalid_regex', message: 'Invalid regex: unclosed group', subject: 'r1' }] });
    expect(markup).toContain('aria-invalid="true"');
    expect(markup).toContain('aria-describedby="rule-error-r1"');
    expect(markup).toContain('Invalid regex: unclosed group');
    expect(markup).toMatch(/disabled=""[^>]*aria-label="Move rule 1 up"|aria-label="Move rule 1 up"[^>]*disabled=""/);
  });

  it('shows the saved match count, or says the rule is not saved', () => {
    expect(render({ outcome: { ruleId: 'r1', matches: 1, error: null, warning: null } })).toContain('1 match');
    expect(render()).toContain('not saved');
    expect(render({ pressed: true })).toContain('aria-pressed="true"');
  });
});

describe('editor and preview states', () => {
  const data: EditorData = { defs: { version: 1, concepts: [], tags: [], assignments: [], exclusions: [], providers: [] }, report: null, problems: new Map(), providers: [], now: 1000, previewing: null };
  const editorActions = { edit: noop, ask: noop, preview: noop, canAdopt: true };

  it('invites the user to start from the crate rule when there is no concept', () => {
    const markup = renderToStaticMarkup(
      <EditorPane view={null} tagId={null} data={data} actions={editorActions} onCreateConcept={noop} onCrateTemplate={noop} />,
    );
    expect(markup).toContain('No tag concept yet');
    expect(markup).toContain('Start from crate rule');
  });

  it('shows loading, indexing and error states of the preview, with a retry', () => {
    expect(pane({ status: 'loading' })).toContain('aria-busy="true"');
    expect(pane({ status: 'indexing' })).toContain('still indexing');
    const failed = pane({ status: 'error', message: '503' });
    expect(failed).toContain('The preview failed');
    expect(failed).toContain('Retry');
  });

  it('shows counts, conflicts, unmatched entities and a cleanup for orphans', () => {
    const markup = pane({ status: 'ready', report });
    expect(markup).toContain('carry the tag');
    expect(markup).toContain('Conflicts (1)');
    expect(markup).toContain('Matched by no tag (4)');
    expect(markup).toContain('Clean up 1 orphan');
  });

  it('shows a rule preview with its sample and a bad pattern as a message', () => {
    const ok = pane({ status: 'ready', report }, { status: 'ready', preview: { count: 3, sample: [{ key: 'k', name: 'add_edge', kind: 'function', file: 'a.rs' }] } });
    expect(ok).toContain('entities matched by this rule');
    expect(ok).toContain('and 2 more');
    const bad = pane({ status: 'ready', report }, { status: 'ready', preview: { count: 0, sample: [], error: { code: 'invalid_glob', message: 'Invalid glob: unclosed' } } });
    expect(bad).toContain('Invalid glob: unclosed');
  });
});
