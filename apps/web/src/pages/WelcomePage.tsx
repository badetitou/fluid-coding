import { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import type { SetupProjectSummary, SetupStatus } from '@fluid-coding/contracts';
import { projectsApi } from '../api/projects';
import { setupApi } from '../api/setup';
import { errorMessage } from '../lib/agentWorkbench';

export function WelcomePage() {
  const [status, setStatus] = useState<SetupStatus | null>(null);
  const [openingId, setOpeningId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setupApi.status().then(setStatus, (reason: unknown) => setError(errorMessage(reason)));
  }, []);

  async function openProject(project: SetupProjectSummary) {
    setOpeningId(project.id);
    setError(null);
    try {
      await projectsApi.activate(project.id);
      window.location.assign('/');
    } catch (reason) {
      setError(errorMessage(reason));
      setOpeningId(null);
    }
  }

  return (
    <main className="welcome-page">
      <section className="welcome-card" aria-labelledby="welcome-title">
        <div className="welcome-brand" aria-hidden="true">f</div>
        <p className="eyebrow">fluid-coding</p>
        <h1 id="welcome-title">Welcome back</h1>
        <p className="welcome-lead">Open a recent local project, or create a new workspace.</p>

        <div className="welcome-actions">
          <Link className="btn btn-primary" to="/setup">Create a new project</Link>
        </div>

        <section className="recent-projects" aria-labelledby="recent-projects-title">
          <div className="recent-projects-head">
            <h2 id="recent-projects-title">Recent projects</h2>
            <span>{status?.projects.length ?? 0}</span>
          </div>
          {status === null && error === null ? <p className="welcome-state">Loading projects…</p> : null}
          {status?.projects.length === 0 ? (
            <p className="welcome-state">No recent project yet. Create one to get started.</p>
          ) : null}
          <div className="recent-project-list">
            {status?.projects.map((project) => (
              <button
                key={project.id}
                type="button"
                className="recent-project"
                disabled={openingId !== null}
                onClick={() => void openProject(project)}
              >
                <span className="recent-project-mark" aria-hidden="true">◆</span>
                <span className="recent-project-copy">
                  <strong>{project.name}</strong>
                  <small>{project.root}</small>
                </span>
                <span className="recent-project-open">
                  {openingId === project.id ? 'Opening…' : 'Open'}
                </span>
              </button>
            ))}
          </div>
          {error ? <p className="welcome-error" role="alert">{error}</p> : null}
        </section>
      </section>
    </main>
  );
}
