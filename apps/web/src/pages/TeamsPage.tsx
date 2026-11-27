import { PageHeader } from '../components/PageHeader';
import { TeamsPanel } from '../teams/TeamsPanel';

/** Top-level Teams view: groups of agents for this project, reachable from the rail. */
export function TeamsPage() {
  return (
    <div className="page page-teams">
      <PageHeader title="Teams" />
      <p className="muted">
        Group agents by role for this project. Provider commands stay in Settings &gt; Agents.
      </p>
      <TeamsPanel />
    </div>
  );
}

export default TeamsPage;
