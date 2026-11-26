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
        <p className="agent-empty" role="status">
          Loading server facts…
        </p>
      ) : facts.length === 0 ? (
        <p className="agent-empty">{empty}</p>
      ) : (
        <ul className="provider-fact-list">
          {facts.map((fact) => (
            <li key={`${fact.group}:${fact.id}`} className="provider-fact">
              <div className="provider-fact-head">
                <code className="provider-fact-id">{fact.id}</code>
                <strong>{fact.label}</strong>
                <Pill tone="muted">{fact.kind}</Pill>
                {fact.selected ? <Pill tone="accent">selected</Pill> : null}
              </div>
              <p className="provider-fact-detail">{fact.detail}</p>
              <div className="provider-fact-meta">
                {fact.meta.map((item) => (
                  <span key={item}>{item}</span>
                ))}
              </div>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}
