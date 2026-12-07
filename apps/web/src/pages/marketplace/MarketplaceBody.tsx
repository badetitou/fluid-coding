import { EmptyState } from '../../components/EmptyState';
import { BuiltinList } from './BuiltinList';
import { PluginRow } from './PluginRow';
import { catalogLine, emptyReason } from './model';
import type { MarketplaceState } from './useMarketplace';

/** The loading, error, empty and list states of the marketplace. */
export function MarketplaceBody({ market }: { market: MarketplaceState }) {
  if (market.loading && !market.view) {
    return <p className="marketplace-state" role="status">Loading plugins…</p>;
  }
  if (market.loadError) {
    return (
      <div className="marketplace-state is-error" role="alert">
        <p>Could not load the plugin catalog: {market.loadError}</p>
        <button type="button" className="btn btn-small" onClick={market.reload}>
          Try again
        </button>
      </div>
    );
  }
  const view = market.view;
  if (!view) return null;
  const reason = emptyReason(view);
  return (
    <>
      {market.actionError ? (
        <p className="marketplace-state is-error" role="alert">
          {market.actionError}
        </p>
      ) : null}
      {view.builtins.length > 0 ? (
        <>
          <h2 className="marketplace-heading">Built-in</h2>
          <p className="marketplace-catalog">Ship with fluid-coding. Switching one off removes it from this project.</p>
          <BuiltinList builtins={view.builtins} busyId={market.busyId} onToggle={market.setEnabled} />
        </>
      ) : null}
      <h2 className="marketplace-heading">Catalog</h2>
      <p className="marketplace-catalog">{catalogLine(view)}</p>
      {reason ? (
        <EmptyState title="No plugins to show" detail={reason} />
      ) : (
        <ul className="plugin-list" aria-label="Plugins">
          {view.plugins.map((plugin) => (
            <PluginRow
              key={plugin.id}
              plugin={plugin}
              busy={market.busyId === plugin.id}
              onInstall={market.install}
              onToggle={market.setEnabled}
            />
          ))}
        </ul>
      )}
    </>
  );
}
