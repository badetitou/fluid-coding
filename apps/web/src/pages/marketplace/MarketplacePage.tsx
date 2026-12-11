import { PageHeader } from '../../components/PageHeader';
import { Panel } from '../../components/Panel';
import { MarketplaceBody } from './MarketplaceBody';
import { StructureSettings } from './StructureSettings';
import { useMarketplace } from './useMarketplace';

/** Browse the project's plugin catalog, install verified plugins, and switch them on or off. */
export function MarketplacePage() {
  const market = useMarketplace();
  return (
    <div className="page">
      <PageHeader title="Plugins" />
      <Panel title="Structure" subtitle="Options for the Structure plugin in this project.">
        <StructureSettings />
      </Panel>
      <Panel
        title="Marketplace"
        subtitle="Review-tab plugins from the project's catalog. Each install is checked against its SHA-256 before it is written."
      >
        <MarketplaceBody market={market} />
      </Panel>
    </div>
  );
}
