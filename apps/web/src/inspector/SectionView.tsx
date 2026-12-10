import type { InspectResponse } from '@fluid-coding/contracts';
import '../styles/plugin-result.css';
import { ResultBody } from '../pages/pluginResult/ResultBody';
import { problemText, sectionKey } from './model';

type Section = InspectResponse['sections'][number];

/** One section: its title with the source that answered, then the shape, or the typed reason it did not. */
export function SectionView({ section }: { section: Section }) {
  const headingId = `insp-s-${sectionKey(section)}`;
  return (
    <section className="insp-section" aria-labelledby={headingId} data-state={section.state}>
      <h3 id={headingId}>
        {section.title}
        <span className="insp-source" title={`Answered by ${section.source}`}>{section.source}</span>
      </h3>
      {section.state === 'ready' ? (
        <ResultBody data={section.data} />
      ) : (
        <p className="insp-problem" data-state={section.state}>
          <span className="insp-problem-tag">{section.state}</span>
          {problemText(section.problem, section.state)}
        </p>
      )}
    </section>
  );
}
