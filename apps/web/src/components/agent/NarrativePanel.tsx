import type { NarrativeResponse } from '@fluid-coding/contracts';
import { Pill } from '../Pill';

interface NarrativePanelProps {
  pluginId: string;
  response: NarrativeResponse | null;
  busy: boolean;
  onPlugin(value: string): void;
  onNarrate(): void;
}

const plugins = [
  { id: 'deterministic', label: 'Deterministic (offline)' },
  { id: 'cli', label: 'LLM CLI' },
];

export function NarrativePanel({ pluginId, response, busy, onPlugin, onNarrate }: NarrativePanelProps) {
  return (
    <section className="narrative-panel" aria-label="Optional narrative enrichment">
      <div className="narrative-flag">Enrichment only · not a source of truth</div>
      <div className="narrative-inner">
        <div className="dock-section-head">
          <span className="dock-eyebrow">narrative · optional LLM</span>
          {response ? (
            <Pill tone={response.deterministic ? 'accent' : 'violet'}>{response.provider}</Pill>
          ) : null}
        </div>
        <div className="run-row">
          <label className="field" htmlFor="narrative-plugin">
            Provider
            <select
              id="narrative-plugin"
              className="field-select"
              value={pluginId}
              onChange={(event) => onPlugin(event.target.value)}
            >
              {plugins.map((plugin) => (
                <option key={plugin.id} value={plugin.id}>
                  {plugin.label}
                </option>
              ))}
            </select>
          </label>
          <button type="button" className="btn btn-small" disabled={busy} onClick={onNarrate}>
            Narrate
          </button>
        </div>
        {response ? (
          <div className="narrative-text">
            <p>{response.text}</p>
            <small>
              {response.model} · {response.deterministic ? 'deterministic' : 'generated'}
            </small>
          </div>
        ) : (
          <p className="panel-note">Facts and checks never depend on this panel.</p>
        )}
      </div>
    </section>
  );
}
