import type { PluginFindings, PluginResult } from '@fluid-coding/contracts';
import { fault } from './faults';

type Finding = PluginFindings['findings'][number];

const CORRECTNESS = 'Behaviour differs from the stated intent of the change';
const STYLE = 'Style nit';
const LAYER = 'A domain file imports from a web layer';

const finding = (id: string, path: string, line: number, rule: string, ruleSummary: string, state: Finding['state'], label: string, extra: Partial<Finding> = {}): Finding => ({
  id,
  path,
  side: 'new',
  line,
  kind: 'chip',
  label,
  confidence: state === 'unverified' ? 'low' : 'likely',
  approximate: false,
  source: rule.startsWith('agent') ? 'agent' : 'structure',
  rule,
  ruleSummary,
  state,
  repeatKey: `${rule}:${id}`,
  ...extra,
});

/** Mock-mode stand-in for a plugin that answers `findings` (ADR-0066), anchored on the mock diffs. */
export const mockFindings: PluginFindings = {
  view: 'findings',
  scope: 'agent review of 5 files, 3 rules',
  findings: [
    finding('f-1', 'src/tags/applyTag.ts', 5, 'agent.correctness', CORRECTNESS, 'verified', 'Applying a tag twice keeps the first assignment instead of replacing it', {
      confidence: 'exact',
      detail: 'The stated intent is "the latest tag wins". applyTag returns early when the key exists, so the second call is ignored.',
    }),
    finding('f-2', 'src/tags/applyTag.ts', 7, 'agent.correctness', CORRECTNESS, 'grounded', 'Empty tag names pass validation and create an unnamed tag'),
    finding('f-3', 'src/tags/orphans.ts', 12, 'structure.layer-rule', LAYER, 'grounded', 'Domain now imports routes.logout (web layer)', { source: 'structure', confidence: 'exact' }),
    finding('f-4', 'src/tags/orphans.ts', 20, 'agent.correctness', CORRECTNESS, 'unverified', 'The sweep treats a tag with a trailing space as an orphan, which also deletes tags of the Pharo packages with names such as "Fluid-Tags-Core " in a repository that was imported from a Smalltalk image', {
      approximate: true,
      confidence: 'low',
    }),
    finding('f-5', 'src/codegraph/SymbolLinker.ts', 3, 'agent.style', STYLE, 'unverified', 'Prefer a named constant'),
    finding('f-6', 'src/codegraph/SymbolLinker.ts', 9, 'agent.style', STYLE, 'unverified', 'Rename `tmp` to say what it holds'),
    finding('f-7', 'src/tags/applyTag.ts', 3, 'agent.style', STYLE, 'unverified', 'Extract this guard into a function'),
    finding('f-8', 'src/auth/login.ts', 40, 'agent.correctness', CORRECTNESS, 'unverified', 'Expired session is rotated, not rejected'),
    finding('f-9', 'src/auth/login.ts', 44, 'structure.layer-rule', LAYER, 'grounded', 'Domain imports a web handler', { source: 'structure' }),
  ],
  shown: 9,
  total: 12,
  rules: [
    { rule: 'agent.correctness', shown: 4, total: 5 },
    { rule: 'structure.layer-rule', shown: 2, total: 4 },
    { rule: 'agent.style', shown: 3, total: 3 },
  ],
};

const nothing: PluginFindings = { view: 'findings', scope: 'agent review of 5 files, 3 rules', findings: [], shown: 0, total: 0, rules: [] };

/** `?fault=none` answers "none found"; otherwise the fixture above. */
export function mockFindingsResult(): PluginResult {
  return { state: 'ready', data: fault() === 'none' ? nothing : mockFindings };
}
