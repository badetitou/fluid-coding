import type { RuleOutcome, TagError, TagKind, TagRule, TagRuleSpec } from '@fluid-coding/contracts';
import { plural, RULE_HINTS, RULE_TYPES, TAG_KINDS, ruleOfType } from './model';

export interface RuleActions {
  change: (spec: TagRuleSpec) => void;
  toggle: (enabled: boolean) => void;
  move: (direction: -1 | 1) => void;
  remove: () => void;
  preview: () => void;
}

interface RuleRowProps {
  rule: TagRule;
  index: number;
  count: number;
  /** What the saved rule matched; absent for a rule not saved yet. */
  outcome: RuleOutcome | undefined;
  problems: readonly TagError[];
  pressed: boolean;
  actions: RuleActions;
}

const value = (spec: TagRuleSpec): string => (spec.type === 'relation' ? spec.target : 'pattern' in spec ? spec.pattern : '');

function withValue(spec: TagRuleSpec, text: string): TagRuleSpec {
  if (spec.type === 'relation') return { ...spec, target: text };
  return spec.type === 'kind' ? spec : { ...spec, pattern: text };
}

/** One rule: its type, value and state, with reorder, preview and delete. A bad value is marked and described. */
export function RuleRow({ rule, index, count, outcome, problems, pressed, actions }: RuleRowProps) {
  const no = index + 1;
  const spec = rule.spec;
  const message = problems[0]?.message ?? outcome?.error?.message;
  const errorId = `rule-error-${rule.id}`;
  return (
    <li className="tags-rule" data-off={!rule.enabled}>
      <div className="tags-row">
        <span className="tags-rule-no" title={`Order ${no}`}>
          {no}
        </span>
        <select
          aria-label={`Rule ${no} type`}
          value={spec.type}
          onChange={(e) => actions.change(ruleOfType(e.target.value as TagRuleSpec['type'], spec))}
        >
          {RULE_TYPES.map(([type, label]) => (
            <option key={type} value={type}>
              {label}
            </option>
          ))}
        </select>
        {spec.type === 'relation' ? (
          <select
            aria-label={`Rule ${no} relation`}
            value={spec.relation}
            onChange={(e) => actions.change({ ...spec, relation: e.target.value === 'calledBy' ? 'calledBy' : 'dependsOn' })}
          >
            <option value="dependsOn">depends on</option>
            <option value="calledBy">is called by</option>
          </select>
        ) : null}
        {spec.type === 'kind' ? (
          <select
            aria-label={`Rule ${no} kind`}
            value={spec.kind}
            onChange={(e) => actions.change({ type: 'kind', kind: e.target.value as TagKind })}
          >
            {TAG_KINDS.map((kind) => (
              <option key={kind} value={kind}>
                {kind}
              </option>
            ))}
          </select>
        ) : (
          <input
            type="text"
            className="tags-rule-value"
            aria-label={`Rule ${no} value`}
            aria-invalid={message ? true : undefined}
            aria-describedby={message ? errorId : undefined}
            placeholder={RULE_HINTS[spec.type]}
            value={value(spec)}
            onChange={(e) => actions.change(withValue(spec, e.target.value))}
          />
        )}
        <span className="tags-count" title="Entities matched when last saved">
          {outcome ? (outcome.error ? 'skipped' : plural(outcome.matches, 'match', 'matches')) : 'not saved'}
        </span>
      </div>
      <div className="tags-row">
        <label className="tags-check">
          <input type="checkbox" checked={rule.enabled} onChange={(e) => actions.toggle(e.target.checked)} />
          Enabled
        </label>
        <button type="button" className="btn btn-small" disabled={index === 0} aria-label={`Move rule ${no} up`} onClick={() => actions.move(-1)}>
          ↑ Up
        </button>
        <button
          type="button"
          className="btn btn-small"
          disabled={index === count - 1}
          aria-label={`Move rule ${no} down`}
          onClick={() => actions.move(1)}
        >
          ↓ Down
        </button>
        <button type="button" className="btn btn-small" aria-pressed={pressed} onClick={actions.preview}>
          Preview this rule
        </button>
        <button type="button" className="btn btn-small btn-danger" aria-label={`Delete rule ${no}`} onClick={actions.remove}>
          Delete
        </button>
      </div>
      {message ? (
        <p className="tags-error" id={errorId} role="alert">
          {message}
        </p>
      ) : outcome?.warning ? (
        <p className="tags-warn">{outcome.warning}</p>
      ) : null}
    </li>
  );
}
