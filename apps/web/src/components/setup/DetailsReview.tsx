import type { PluginManifest, SetupProposal } from '@fluid-coding/contracts';
import type { ProposalPatch } from '../../lib/setupEdit';
import { PluginChoices } from './PluginChoices';
import { ReviewBasics } from './ReviewBasics';
import { ReviewNotices } from './ReviewNotices';

interface DetailsReviewProps {
  proposal: SetupProposal;
  plugins: readonly PluginManifest[];
  onEdit(patch: ProposalPatch): void;
  onTogglePlugin(pluginId: string): void;
}

/** The editable proposal: name, repositories, plugins, questions. Same data Create applies. */
export function DetailsReview({ proposal, plugins, onEdit, onTogglePlugin }: DetailsReviewProps) {
  return (
    <div className="grid gap-4">
      <ReviewBasics proposal={proposal} onEdit={onEdit} />
      <section aria-label="Proposed plugins">
        <p className="mb-2 text-sm text-muted-foreground">Plugins and reasons</p>
        <PluginChoices choices={proposal.plugins} plugins={plugins} onToggle={onTogglePlugin} />
      </section>
      <ReviewNotices warnings={proposal.warnings} questions={proposal.questions} />
    </div>
  );
}
