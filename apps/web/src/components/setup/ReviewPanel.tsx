import type { PluginManifest, SetupProposal } from '@fluid-coding/contracts';
import { Panel } from '../Panel';
import { Pill } from '../Pill';
import type { ProposalPatch } from '../../lib/setupEdit';
import { PluginChoices } from './PluginChoices';
import { ReviewBasics } from './ReviewBasics';
import { ReviewNotices } from './ReviewNotices';

interface ReviewPanelProps {
  proposal: SetupProposal;
  plugins: readonly PluginManifest[];
  onEdit(patch: ProposalPatch): void;
  onTogglePlugin(pluginId: string): void;
}

export function ReviewPanel({ proposal, plugins, onEdit, onTogglePlugin }: ReviewPanelProps) {
  return (
    <Panel
      title="Review proposal"
      subtitle="edit before applying · nothing is written yet"
      actions={<Pill tone="violet">{proposal.source}</Pill>}
    >
      <div className="run-form">
        <ReviewBasics proposal={proposal} onEdit={onEdit} />
        <section aria-label="Proposed plugins">
          <p className="eyebrow">Plugins and reasons</p>
          <PluginChoices
            choices={proposal.plugins}
            plugins={plugins}
            onToggle={onTogglePlugin}
          />
        </section>
        <ReviewNotices warnings={proposal.warnings} questions={proposal.questions} />
      </div>
    </Panel>
  );
}
