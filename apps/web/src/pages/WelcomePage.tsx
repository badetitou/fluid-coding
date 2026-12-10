import { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import type { SetupProjectSummary, SetupStatus } from '@fluid-coding/contracts';
import { CircleAlert, FolderGit2, Loader2, Plus } from 'lucide-react';
import { Alert, AlertDescription } from '../components/ui/alert';
import { Badge } from '../components/ui/badge';
import { Button } from '../components/ui/button';
import { Skeleton } from '../components/ui/skeleton';
import { projectsApi } from '../api/projects';
import { setupApi } from '../api/setup';
import { errorMessage } from '../lib/agentWorkbench';
import { welcomeTitle } from './welcome/model';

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
    <main className="grid min-h-screen place-items-center bg-background px-5 py-10">
      <section className="w-full max-w-[680px]" aria-labelledby="welcome-title">
        <div className="mb-4.5 grid size-14 place-items-center rounded-lg border border-primary/55 bg-gradient-to-br from-primary/15 to-info/15 font-mono text-2xl font-bold text-primary shadow-lg" aria-hidden="true">f</div>
        <h1 className="mt-1 text-[length:var(--fs-display)] tracking-tight max-sm:text-3xl" id="welcome-title">{welcomeTitle(status?.projects.length ?? null)}</h1>

        <div className="mt-6 mb-7">
          <Button asChild size="lg">
            <Link to="/setup"><Plus /> Create a new project</Link>
          </Button>
        </div>

        <section className="border-t pt-4.5" aria-labelledby="recent-projects-title">
          <div className="mb-2 flex items-center justify-between">
            <h2 className="text-base" id="recent-projects-title">Recent projects</h2>
            <Badge variant="secondary" className="text-muted-foreground">{status?.projects.length ?? 0}</Badge>
          </div>
          {status === null && error === null ? (
            <div className="grid gap-2" role="status" aria-label="Loading projects">
              <Skeleton className="h-14" />
              <Skeleton className="h-14" />
              <span className="sr-only">Loading projects…</span>
            </div>
          ) : null}
          {status?.projects.length === 0 ? (
            <p className="px-1 py-4 text-sm text-muted-foreground">No recent project yet. Create one to get started.</p>
          ) : null}
          <div className="grid gap-2">
            {status?.projects.map((project) => (
              <Button
                key={project.id}
                variant="outline"
                className="h-auto w-full justify-start gap-3.5 px-3.5 py-3 text-left font-normal transition-transform hover:-translate-y-px motion-reduce:transition-none motion-reduce:hover:translate-y-0 disabled:cursor-wait"
                disabled={openingId !== null}
                onClick={() => void openProject(project)}
              >
                <FolderGit2 className="text-info" aria-hidden="true" />
                <span className="grid min-w-0 flex-1 gap-0.5">
                  <strong className="truncate">{project.name}</strong>
                  <small className="truncate text-sm text-muted-foreground">{project.root}</small>
                </span>
                <span className="flex items-center gap-1.5 text-sm font-bold text-primary">
                  {openingId === project.id ? <Loader2 className="animate-spin motion-reduce:animate-none" /> : null}
                  {openingId === project.id ? 'Opening…' : 'Open'}
                </span>
              </Button>
            ))}
          </div>
          {error ? (
            <Alert variant="destructive" className="mt-3 px-3 py-2">
              <CircleAlert />
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          ) : null}
        </section>
      </section>
    </main>
  );
}
