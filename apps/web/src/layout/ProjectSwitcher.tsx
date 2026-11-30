import { useRef, useState } from 'react';
import { Link } from 'react-router-dom';
import type { Project } from '@fluid-coding/contracts';
import { projectsApi } from '../api/projects';
import { useReloadWorkspace, useWorkspace } from '../app/WorkspaceDataProvider';
import { Icon } from '../components/Icon';

export function ProjectSwitcher() {
  const menuRef = useRef<HTMLDetailsElement>(null);
  const workspace = useWorkspace();
  const reloadWorkspace = useReloadWorkspace();
  const [projects, setProjects] = useState<Project[] | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadProjects = () => {
    if (projects) return;
    setError(null);
    void projectsApi.list().then(setProjects, (reason: unknown) => {
      setError(reason instanceof Error ? reason.message : 'Could not list projects.');
    });
  };

  const activate = async (project: Project) => {
    if (project.id === workspace.projectId) return;
    setBusyId(project.id);
    setError(null);
    try {
      await projectsApi.activate(project.id);
      await reloadWorkspace();
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Could not activate this project.');
      setBusyId(null);
    }
  };

  return (
    <details ref={menuRef} className="project-switcher" onToggle={loadProjects}>
      <summary
        className="project-switcher-trigger"
        aria-label={`Switch project, currently ${workspace.repo.name}`}
      >
        <span className="repo-mark" aria-hidden="true" />
        {workspace.repo.owner !== null ? <span className="repo-owner">{workspace.repo.owner} /</span> : null}
        <strong className="repo-name">{workspace.repo.name}</strong>
        <span className="project-chevron" aria-hidden="true" />
      </summary>
      <div className="project-menu">
        <p className="project-menu-label">Projects</p>
        {projects === null && error === null ? <p className="project-menu-state">Loading…</p> : null}
        <div className="project-menu-list" role="list">
          {projects?.map((project) => {
            const active = project.id === workspace.projectId;
            return (
              <button
                type="button"
                className="project-menu-item"
                data-active={active}
                disabled={active || busyId !== null}
                onClick={() => void activate(project)}
                role="listitem"
                key={project.id}
              >
                <span><b>{project.name}</b><small>{project.workspaceRoot}</small></span>
                {active ? <span className="project-active">Current</span> : null}
                {busyId === project.id ? <span className="project-active">Opening…</span> : null}
              </button>
            );
          })}
        </div>
        {error ? <p className="project-menu-error" role="alert">{error}</p> : null}
        <Link className="project-create" to="/setup" onClick={() => menuRef.current?.removeAttribute('open')}>
          <Icon name="plus" size={14} /> Create a new project
        </Link>
      </div>
    </details>
  );
}
