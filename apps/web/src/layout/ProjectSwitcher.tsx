import { useState } from 'react';
import { Link } from 'react-router-dom';
import { ChevronDown, Plus } from 'lucide-react';
import type { Project } from '@fluid-coding/contracts';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';
import { projectsApi } from '../api/projects';
import { useReloadWorkspace, useWorkspace } from '../app/WorkspaceDataProvider';
import { MenuItemButton, MenuLabel } from './menuParts';

export function ProjectSwitcher() {
  const workspace = useWorkspace();
  const reloadWorkspace = useReloadWorkspace();
  const [open, setOpen] = useState(false);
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

  const onOpenChange = (next: boolean) => {
    setOpen(next);
    if (next) loadProjects();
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
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger
        className={cn(
          'group -ml-1.5 flex h-6 min-w-0 items-center gap-2.5 rounded-md px-1.5 text-sm outline-none hover:bg-card focus-visible:ring-[3px] focus-visible:ring-ring/50 data-[state=open]:bg-card',
        )}
        aria-label={`Switch project, currently ${workspace.repo.name}`}
      >
        <span className="size-3 shrink-0 rotate-45 rounded-sm border-2 border-primary" aria-hidden="true" />
        {workspace.repo.owner !== null ? (
          <span className="truncate text-muted-foreground max-sm:hidden">{workspace.repo.owner} /</span>
        ) : null}
        <strong className="truncate text-lg">{workspace.repo.name}</strong>
        <ChevronDown
          aria-hidden="true"
          className="size-3.5 shrink-0 text-muted-foreground transition-transform duration-150 group-data-[state=open]:rotate-180 motion-reduce:transition-none"
        />
      </PopoverTrigger>
      <PopoverContent align="start" className="w-[min(360px,calc(100vw-2.25rem))] p-2">
        <MenuLabel>Projects</MenuLabel>
        {projects === null && error === null ? (
          <div className="grid gap-1.5 p-2" role="status" aria-label="Loading projects">
            <Skeleton className="h-8 w-full" />
            <Skeleton className="h-8 w-4/5" />
          </div>
        ) : null}
        <div className="max-h-70 overflow-y-auto overscroll-contain" role="list">
          {projects?.map((project) => {
            const active = project.id === workspace.projectId;
            return (
              <MenuItemButton
                key={project.id}
                active={active}
                disabled={active || busyId !== null}
                onClick={() => void activate(project)}
                title={project.name}
                detail={project.workspaceRoot}
                status={active ? 'Current' : busyId === project.id ? 'Opening…' : null}
              />
            );
          })}
        </div>
        {projects?.length === 0 ? (
          <p className="m-0 p-2.5 text-sm text-muted-foreground">No project yet.</p>
        ) : null}
        {error ? (
          <p className="m-0 p-2.5 text-sm text-destructive" role="alert">{error}</p>
        ) : null}
        <Link
          className="mt-1 flex items-center gap-2 rounded-md px-2.5 py-2 text-sm text-primary outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50"
          to="/setup"
          onClick={() => setOpen(false)}
        >
          <Plus aria-hidden="true" className="size-3.5" /> Create a new project
        </Link>
      </PopoverContent>
    </Popover>
  );
}
