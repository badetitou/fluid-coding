import { Pill } from '../Pill';
import { Panel } from '../Panel';
import { useLanguageProviders } from '../../hooks/useLanguageProviders';
import { LanguageQuerySummary } from './LanguageQuerySummary';
import { ProviderManifestList } from './ProviderManifestList';

interface LanguageProviderPanelProps {
  path: string;
  source: string;
}

export function LanguageProviderPanel({ path, source }: LanguageProviderPanelProps) {
  const { providers, result, error } = useLanguageProviders(path, source);
  return (
    <Panel
      title="Language providers"
      subtitle="static plugins · local hover and definition"
      actions={<Pill tone="muted">{providers.length} manifests</Pill>}
    >
      {error ? <p className="task-error">{error}</p> : null}
      <div className="provider-grid">
        <ProviderManifestList providers={providers} activeProviderId={result?.providerId} />
        <LanguageQuerySummary result={result} />
      </div>
    </Panel>
  );
}
