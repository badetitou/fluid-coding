import { PageHeader } from '../../components/PageHeader';
import { Panel } from '../../components/Panel';
import { MarketplaceBody } from './MarketplaceBody';
import { useMarketplace } from './useMarketplace';
import './marketplace.css';

/** Browse the project's plugin catalog, install verified plugins, and switch them on or off. */
export function MarketplacePage() {
  const market = useMarketplace();
  return (
    <div className="page marketplace-page">
      <PageHeader title="Plugins" />
      <Panel
        title="Marketplace"
        subtitle="Review-tab plugins from the project's catalog. Each install is checked against its SHA-256 before it is written."
      >
        <MarketplaceBody market={market} />
      </Panel>
    </div>
  );
}
