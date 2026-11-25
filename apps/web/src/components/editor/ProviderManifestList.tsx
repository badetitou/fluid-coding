import type { LanguageProviderManifests } from '@fluid-coding/contracts';

interface ProviderManifestListProps {
  providers: LanguageProviderManifests;
  activeProviderId?: string;
}

export function ProviderManifestList({ providers, activeProviderId }: ProviderManifestListProps) {
  return (
    <ul className="provider-list">
      {providers.map((provider) => (
        <li
          key={provider.id}
          className="provider-card"
          data-active={provider.id === activeProviderId}
        >
          <div className="provider-card-head">
            <strong>{provider.label}</strong>
            <code>{provider.mode}</code>
          </div>
          <p className="provider-languages">{provider.languages.join(' · ')}</p>
          <div className="provider-caps">
            {Object.entries(provider.capabilities)
              .filter(([, enabled]) => enabled === true)
              .map(([name]) => (
                <span key={name} className="provider-cap">
                  {name}
                </span>
              ))}
          </div>
        </li>
      ))}
    </ul>
  );
}
