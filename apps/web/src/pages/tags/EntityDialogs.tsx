import type { TagAssignment, TagDefinitions, TagKind, TagRuleSpec } from '@fluid-coding/contracts';
import { tagsApi } from '../../api/tags';
import { addAssignment, addRule } from './edit';
import { RULE_HINTS, RULE_TYPES, ruleIsBlank } from './model';
import { PromptDialog } from './PromptDialog';

type Edit = (change: (current: TagDefinitions) => TagDefinitions) => void;

function ruleFromValues(values: Record<string, string>): TagRuleSpec {
  const type = values['type'] ?? 'crate';
  const text = values['value'] ?? '';
  if (type === 'kind') return { type, kind: text === 'crate' || text === 'module' || text === 'type' ? text : 'function' };
  if (type === 'relation') {
    return { type, relation: values['relation'] === 'calledBy' ? 'calledBy' : 'dependsOn', target: text };
  }
  return { type: type === 'path' || type === 'name' ? type : 'crate', pattern: text };
}

interface RuleDialogProps {
  tagId: string;
  scope: readonly TagKind[];
  edit: Edit;
  close: () => void;
}

/** Adds a rule; the server's preview refuses a bad glob or regex before it reaches the working copy. */
export function RuleDialog({ tagId, scope, edit, close }: RuleDialogProps) {
  return (
    <PromptDialog
      title="Add rule"
      submitLabel="Add rule"
      fields={[
        { name: 'type', label: 'Rule type', options: RULE_TYPES },
        {
          name: 'relation',
          label: 'Relation (only for "By relation")',
          options: [
            ['dependsOn', 'depends on'],
            ['calledBy', 'is called by'],
          ],
        },
        {
          name: 'value',
          label: 'Value',
          placeholder: RULE_HINTS.crate,
          hint: 'Glob: * within a segment, ** across, {a,b}. Name: a regular expression. Kind: crate, module, type or function. Relation: a crate or an entity key.',
        },
      ]}
      onCancel={close}
      onSubmit={async (values) => {
        const spec = ruleFromValues(values);
        if (ruleIsBlank(spec)) return 'Give the rule a value.';
        const preview = await tagsApi.preview(spec, [...scope]).catch(() => null);
        if (preview?.error) return preview.error.message;
        edit((current) => addRule(current, tagId, spec).defs);
        close();
        return null;
      }}
    />
  );
}

interface EntityDialogProps {
  tagId: string;
  list: 'assignments' | 'exclusions';
  edit: Edit;
  close: () => void;
}

/** Assigns or excludes one entity by its Model key, after checking the Model knows it. */
export function EntityDialog({ tagId, list, edit, close }: EntityDialogProps) {
  const exclude = list === 'exclusions';
  return (
    <PromptDialog
      title={exclude ? 'Exclude entity' : 'Assign entity'}
      submitLabel={exclude ? 'Exclude' : 'Assign'}
      fields={[
        {
          name: 'entity',
          label: 'Model entity key',
          hint: exclude ? 'The entity and everything below it no longer carry this tag.' : 'A manual assignment beats every rule.',
        },
      ]}
      onCancel={close}
      onSubmit={async (values) => {
        const entity = values['entity'] ?? '';
        if (!entity) return 'Name an entity key.';
        const known = await tagsApi.resolve([entity]).then((answer) => entity in answer.tags, () => true);
        if (!known) return 'No entity with this key in the Model.';
        const item: TagAssignment = { tagId, entity };
        edit((current) => addAssignment(current, item, list));
        close();
        return null;
      }}
    />
  );
}
