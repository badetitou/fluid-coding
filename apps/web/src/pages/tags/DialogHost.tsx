import type { TagConcept, TagDefinitions } from '@fluid-coding/contracts';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { DeleteConfirmation } from '../../lib/taskDelete';
import { addConcept, addTag } from './edit';
import { EntityDialog, RuleDialog } from './EntityDialogs';
import { PromptDialog } from './PromptDialog';
import type { Selection } from './selection';

export type DialogRequest =
  | { kind: 'concept' }
  | { kind: 'tag'; conceptId: string; conceptName: string }
  | { kind: 'rule'; tagId: string }
  | { kind: 'entity'; tagId: string; list: 'assignments' | 'exclusions' }
  | { kind: 'adopt'; tagId: string }
  | { kind: 'confirm'; confirmation: DeleteConfirmation; run: () => void };

interface DialogHostProps {
  request: DialogRequest | null;
  defs: TagDefinitions;
  /** The user's own concepts that take hand-made tags (no generator, not from a plugin). */
  targets: readonly TagConcept[];
  edit: (change: (current: TagDefinitions) => TagDefinitions) => void;
  select: (selection: Selection) => void;
  adopt: (tagId: string, conceptId: string) => void;
  close: () => void;
}

/** Renders the one open dialog of the Tags page and applies its answer to the working copy. */
export function DialogHost({ request, defs, targets, edit, select, adopt, close }: DialogHostProps) {
  if (!request) return null;
  switch (request.kind) {
    case 'confirm':
      return (
        <ConfirmDialog
          confirmation={request.confirmation}
          onCancel={close}
          onConfirm={() => {
            request.run();
            close();
          }}
        />
      );
    case 'concept':
      return (
        <PromptDialog
          title="New concept"
          submitLabel="Create"
          fields={[{ name: 'name', label: 'Name', hint: 'A dimension such as Layer or Ownership.' }]}
          onCancel={close}
          onSubmit={(values) => {
            const name = values['name'] ?? '';
            if (!name) return 'Name is required.';
            const created = addConcept(defs, name);
            edit(() => created.defs);
            select({ conceptId: created.id, tagId: null });
            close();
            return null;
          }}
        />
      );
    case 'tag':
      return (
        <PromptDialog
          title={`New tag in ${request.conceptName}`}
          submitLabel="Create"
          fields={[{ name: 'name', label: 'Name' }]}
          onCancel={close}
          onSubmit={(values) => {
            const name = values['name'] ?? '';
            if (!name) return 'Name is required.';
            const created = addTag(defs, request.conceptId, name);
            edit(() => created.defs);
            select({ conceptId: request.conceptId, tagId: created.id });
            close();
            return null;
          }}
        />
      );
    case 'rule': {
      const conceptId = defs.tags.find((t) => t.id === request.tagId)?.conceptId;
      const scope = defs.concepts.find((c) => c.id === conceptId)?.scope ?? [];
      return <RuleDialog tagId={request.tagId} scope={scope} edit={edit} close={close} />;
    }
    case 'entity':
      return <EntityDialog tagId={request.tagId} list={request.list} edit={edit} close={close} />;
    case 'adopt':
      return (
        <PromptDialog
          title="Adopt as editable copy"
          submitLabel="Adopt"
          fields={[{ name: 'concept', label: 'Into concept', options: targets.map((c): [string, string] => [c.id, c.name]) }]}
          onCancel={close}
          onSubmit={(values) => {
            const concept = values['concept'] ?? '';
            if (!concept) return 'Create one of your own concepts first.';
            adopt(request.tagId, concept);
            close();
            return null;
          }}
        />
      );
  }
}
