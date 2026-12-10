import type { RuleOutcome, Tag, TagDefinitions, TagError, TagKind } from '@fluid-coding/contracts';
import { moveRule, patchRule, removeRule } from './edit';
import { RuleRow } from './RuleRow';

interface RuleListProps {
  tag: Tag;
  scope: readonly TagKind[];
  outcomes: ReadonlyMap<string, RuleOutcome>;
  problems: ReadonlyMap<string, TagError[]>;
  /** The rule whose preview is open. */
  previewing: string | null;
  edit: (change: (current: TagDefinitions) => TagDefinitions) => void;
  onPreview: (ruleId: string, scope: TagKind[]) => void;
}

/** The tag's automatic rules, in the order they are evaluated. */
export function RuleList({ tag, scope, outcomes, problems, previewing, edit, onPreview }: RuleListProps) {
  if (tag.rules.length === 0) return <p className="tags-hint">No rule: this tag is assigned by hand only.</p>;
  return (
    <ol className="tags-list tags-rules">
      {tag.rules.map((rule, index) => (
        <RuleRow
          key={rule.id}
          rule={rule}
          index={index}
          count={tag.rules.length}
          outcome={outcomes.get(rule.id)}
          problems={problems.get(rule.id) ?? []}
          pressed={previewing === rule.id}
          actions={{
            change: (spec) => edit((defs) => patchRule(defs, tag.id, rule.id, { spec })),
            toggle: (enabled) => edit((defs) => patchRule(defs, tag.id, rule.id, { enabled })),
            move: (direction) => edit((defs) => moveRule(defs, tag.id, rule.id, direction)),
            remove: () => edit((defs) => removeRule(defs, tag.id, rule.id)),
            preview: () => onPreview(rule.id, [...scope]),
          }}
        />
      ))}
    </ol>
  );
}
