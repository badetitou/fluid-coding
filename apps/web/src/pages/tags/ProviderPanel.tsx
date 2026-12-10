import type { TagConsumer, TagProviderStatus } from '@fluid-coding/contracts';
import { computedAgo, plural, providerPill } from './model';

interface ProviderPanelProps {
  providers: readonly TagProviderStatus[];
  consumers: readonly TagConsumer[];
  /** The provider whose switch or recompute is running; its row is busy. */
  busyId: string | null;
  /** Current time in Unix seconds, so ages are not read from the clock while rendering. */
  now: number;
  onToggle: (id: string, enabled: boolean) => void;
  onRecompute: (id: string) => void;
}

/** The plugins that provide tags, with a switch and a recompute each, and the plugins that read tags. */
export function ProviderPanel({ providers, consumers, busyId, now, onToggle, onRecompute }: ProviderPanelProps) {
  return (
    <section className="panel tags-providers" aria-label="Tag providers and consumers">
      <div className="tags-providers-col">
        <h3 className="tags-eyebrow">Tag providers</h3>
        {providers.length === 0 ? (
          <p className="tags-hint">No installed plugin provides tags. A plugin offers the analysis result <code>tags.provide</code>.</p>
        ) : null}
        {providers.map((provider) => {
          const pill = providerPill(provider);
          const busy = busyId === provider.id;
          return (
            <div key={provider.id} className="tags-provider" aria-busy={busy}>
              <div className="tags-row">
                <b>{provider.label}</b>
                <span className="tags-pill tags-pill-plugin">plugin</span>
                <span className={`tags-pill tags-pill-${pill.tone}`}>{pill.label}</span>
                <span className="tags-hint">{provider.id}</span>
              </div>
              <p className="tags-hint">
                Last computed {computedAgo(provider.computedAt, now)} · {plural(provider.entityCount, 'entity', 'entities')} tagged
              </p>
              {provider.state === 'failed' && provider.error ? (
                <p className="tags-error" role="alert">
                  {provider.error} Its tags are stale; other concepts are unaffected.
                </p>
              ) : null}
              <div className="tags-row">
                <label className="tags-check">
                  <input
                    type="checkbox"
                    checked={provider.enabled}
                    disabled={busy}
                    onChange={(event) => onToggle(provider.id, event.target.checked)}
                  />
                  Enabled
                </label>
                <button
                  type="button"
                  className="btn btn-small"
                  disabled={busy || !provider.enabled}
                  onClick={() => onRecompute(provider.id)}
                >
                  {busy ? 'Recomputing…' : 'Recompute now'}
                </button>
              </div>
            </div>
          );
        })}
      </div>
      <div className="tags-providers-col">
        <h3 className="tags-eyebrow">Plugins that read tags</h3>
        {consumers.length === 0 ? (
          <p className="tags-hint">None yet. A plugin opts in with <code>consumes: ["tags"]</code> in its manifest.</p>
        ) : (
          <ul className="tags-list">
            {consumers.map((consumer) => (
              <li key={consumer.id}>
                <b>{consumer.label}</b> <span className="tags-hint">{consumer.id}</span>
                <span className={`tags-pill ${consumer.enabled ? 'tags-pill-ok' : 'tags-pill-off'}`}>
                  {consumer.enabled ? 'Active' : 'Not bound'}
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
