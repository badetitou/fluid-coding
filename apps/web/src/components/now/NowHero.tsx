import { Link } from 'react-router-dom';
import type { BriefFacts } from '../../lib/brief';
import { plural } from '../../lib/format';
import { Pill } from '../Pill';

interface NowHeroProps {
  facts: BriefFacts;
}

export function NowHero({ facts: briefFacts }: NowHeroProps) {
  return (
    <section className="hero">
      <div className="hero-copy">
        <p className="eyebrow">
          <span className="live-dot" aria-hidden="true" />
          working tree · main → HEAD
        </p>
        <h1>Review the current change.</h1>
        <div className="hero-actions">
          <Link className="btn btn-primary" to="/changes">
            Open change review
          </Link>
          <Link className="btn" to="/structure">
            Inspect structure
          </Link>
        </div>
      </div>
      <div className="hero-panel" aria-label="Current change summary">
        <div className="hero-panel-head">
          <span className="brief-label">current change</span>
          <Pill tone="warn" dot>
            medium risk
          </Pill>
        </div>
        <div className="hero-panel-row">
          <span>base</span>
          <code>main</code>
        </div>
        <div className="hero-panel-row">
          <span>working tree</span>
          <code>{plural(briefFacts.files, 'file')}</code>
        </div>
        <div className="hero-panel-row">
          <span>diff</span>
          <code>
            <span className="diff-add">+{briefFacts.additions}</span>{' '}
            <span className="diff-del">−{briefFacts.deletions}</span>
          </code>
        </div>
        <div className="hero-panel-row">
          <span>checks</span>
          <code>
            {briefFacts.checkCounts.fail} fail · {briefFacts.checkCounts.warn} warn
          </code>
        </div>
        <div className="hero-panel-row">
          <span>intent</span>
          <Pill tone="violet">agent</Pill>
        </div>
      </div>
    </section>
  );
}
