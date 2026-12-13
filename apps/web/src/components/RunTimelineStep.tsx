import { cn } from '@/lib/utils';

interface RunTimelineStepProps {
  label: string;
  age: string;
  /** The newest step of a live run: brighter dot and text. */
  current: boolean;
  /** The last item draws no connector below its dot. */
  last: boolean;
}

/** One tool call: dot, label (two lines at most), relative time on the right, connector to the next dot. */
export function RunTimelineStep({ label, age, current, last }: RunTimelineStepProps) {
  return (
    <li
      data-slot="run-step"
      data-current={current || undefined}
      className="relative flex min-w-0 items-start gap-2 pb-2 pl-4 text-xs last:pb-0 animate-in fade-in-0 motion-reduce:animate-none"
    >
      {last ? null : <span aria-hidden="true" className="absolute top-3 bottom-0 left-[3px] w-px bg-line-soft" />}
      <span
        aria-hidden="true"
        className={cn('absolute top-1 left-0 size-[7px] rounded-full', current ? 'bg-primary' : 'bg-muted-foreground/50')}
      />
      <span className={cn('line-clamp-2 min-w-0 flex-1 [overflow-wrap:anywhere]', current ? 'text-foreground' : 'text-muted-foreground')} title={label}>
        {label}
      </span>
      {age ? <time className="shrink-0 text-muted-foreground tabular-nums">{age}</time> : null}
    </li>
  );
}
