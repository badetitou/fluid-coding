import { PageHeader } from '../components/PageHeader';
import { AssistantPanel } from '../teams/AssistantPanel';
import { TeamsPanel } from '../teams/TeamsPanel';
import { useTeams } from '../teams/useTeams';

/** Top-level Teams view: groups of agents for this project, reachable from the rail. */
export function TeamsPage() {
  const teams = useTeams();
  return (
    <div className="page page-teams">
      <PageHeader title="Teams" />
      <p className="muted">
        Group agents by role for this project. Provider commands stay in Settings &gt; Agents.
      </p>
      <TeamsPanel teams={teams} />
      {teams.loading || teams.loadError ? null : <AssistantPanel teams={teams} />}
    </div>
  );
}

export default TeamsPage;
