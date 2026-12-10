import { Badge } from '@/components/ui/badge';
import { Skeleton } from '@/components/ui/skeleton';
import { Panel } from '../../components/Panel';
import { Pill } from '../../components/Pill';
import type { ProviderFact } from './model';

interface ProviderListProps {
  title: string;
  subtitle: string;
  loading: boolean;
  facts: ProviderFact[];
  empty: string;
}

/** Renders only the facts a validated server response supplied; no health inference. */
export function ProviderList({ title, subtitle, loading, facts, empty }: ProviderListProps) {
  return (
    <Panel title={title} subtitle={subtitle} flush>
      {loading ? (
        <div className="grid gap-2 p-3" role="status">
          <span className="sr-only">Loading server facts…</span>
          <Skeleton className="h-14 w-full" />
          <Skeleton className="h-14 w-full" />
        </div>
      ) : facts.length === 0 ? (
        <p className="m-0 px-3.5 py-3 text-sm leading-normal text-muted-foreground">{empty}</p>
      ) : (
        <ul className="m-0 grid list-none gap-2 px-3.5 py-3">
          {facts.map((fact) => (
            <li key={`${fact.group}:${fact.id}`} className="grid gap-1 rounded-lg border border-border/60 bg-card px-3 py-2.5">
              <div className="flex flex-wrap items-center gap-2">
                <code className="text-xs text-primary">{fact.id}</code>
                <strong>{fact.label}</strong>
                <Pill tone="muted">{fact.kind}</Pill>
                {fact.selected ? <Pill tone="accent">selected</Pill> : null}
              </div>
              <p className="m-0 break-words text-xs text-foreground/80">{fact.detail}</p>
              <div className="flex flex-wrap gap-1.5">
                {fact.meta.map((item) => (
                  <Badge key={item} variant="outline" className="rounded-sm font-mono text-[10px] text-muted-foreground">
                    {item}
                  </Badge>
                ))}
              </div>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}
