import type { InspectResponse } from '@fluid-coding/contracts';
import { Badge } from '@/components/ui/badge';
import { ResultBody } from '../pages/pluginResult/ResultBody';
import { problemText, sectionKey } from './model';

type Section = InspectResponse['sections'][number];

/** One section: its title with the source that answered, then the shape, or the typed reason it did not. */
export function SectionView({ section }: { section: Section }) {
  const headingId = `insp-s-${sectionKey(section)}`;
  return (
    <section className="grid min-w-0 gap-1" aria-labelledby={headingId} data-state={section.state}>
      <h3 id={headingId} className="m-0 flex items-baseline gap-2 text-sm font-semibold tracking-wider text-muted-foreground uppercase">
        {section.title}
        <span className="ml-auto text-right font-normal tracking-normal break-words normal-case" title={`Answered by ${section.source}`}>{section.source}</span>
      </h3>
      {section.state === 'ready' ? (
        <ResultBody data={section.data} compact />
      ) : (
        <p className="m-0 flex flex-wrap items-baseline gap-2 text-sm break-words text-muted-foreground" data-state={section.state}>
          <Badge variant="outline" className={section.state === 'failed' ? 'border-warning font-mono text-warning' : 'font-mono'}>{section.state}</Badge>
          {problemText(section.problem, section.state)}
        </p>
      )}
    </section>
  );
}
