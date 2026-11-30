import {
  setupProposalSchema,
  type PluginManifest,
  type SetupPluginChoice,
  type SetupProposal,
  type SetupRepoProposal,
} from '@fluid-coding/contracts';

export function validateProposal(value: unknown): SetupProposal {
  return setupProposalSchema.parse(value);
}

export interface ProposalPatch {
  name?: string;
  root?: string;
  repos?: SetupRepoProposal[];
  plugins?: SetupPluginChoice[];
  trust?: SetupProposal['trust'];
  taskProvider?: SetupProposal['taskProvider'];
  questions?: string[];
  warnings?: string[];
}

/** Every user edit goes back through the contract before it can be applied. */
export function mergeProposal(base: SetupProposal, patch: ProposalPatch): SetupProposal {
  return setupProposalSchema.parse({
    ...base,
    ...(patch.name !== undefined || patch.root !== undefined
      ? {
          project: {
            name: patch.name ?? base.project.name,
            root: patch.root ?? base.project.root,
          },
        }
      : {}),
    ...(patch.repos !== undefined ? { repos: patch.repos } : {}),
    ...(patch.plugins !== undefined ? { plugins: patch.plugins } : {}),
    ...(patch.trust !== undefined ? { trust: patch.trust } : {}),
    ...(patch.taskProvider !== undefined ? { taskProvider: patch.taskProvider } : {}),
    ...(patch.questions !== undefined ? { questions: patch.questions } : {}),
    ...(patch.warnings !== undefined ? { warnings: patch.warnings } : {}),
  });
}

export function togglePlugin(
  proposal: SetupProposal,
  pluginId: string,
  knownIds?: readonly string[],
  manifests?: readonly PluginManifest[],
): SetupProposal {
  const current = setupProposalSchema.parse(proposal);
  if (knownIds && !knownIds.includes(pluginId)) {
    return setupProposalSchema.parse({
      ...current,
      warnings: [...current.warnings, `Unknown plugin "${pluginId}" was not changed.`],
    });
  }
  const exists = current.plugins.some((choice) => choice.id === pluginId);
  const plugins = exists
    ? current.plugins.map((choice) =>
        choice.id === pluginId ? { ...choice, enabled: !choice.enabled } : choice,
      )
    : [...current.plugins, { id: pluginId, enabled: true, reason: 'Enabled during review.' }];
  // A disabled plugin must not leave permissions the server would reject at Apply.
  const enabled = new Set(plugins.filter((choice) => choice.enabled).map((choice) => choice.id));
  const permissions = manifests
    ? current.permissions.filter((permission) =>
        manifests.some(
          (manifest) =>
            enabled.has(manifest.id) &&
            (manifest.permissions as readonly string[]).includes(permission),
        ),
      )
    : current.permissions;
  return setupProposalSchema.parse({ ...current, plugins, permissions });
}
