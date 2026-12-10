import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { EmptyState } from '../../components/EmptyState';
import { BuiltinList } from './BuiltinList';
import { PluginRow } from './PluginRow';
import { catalogLine, emptyReason } from './model';
import type { MarketplaceState } from './useMarketplace';

/** The loading, error, empty and list states of the marketplace. */
export function MarketplaceBody({ market }: { market: MarketplaceState }) {
  if (market.loading && !market.view) {
    return (
      <div className="mt-3 grid gap-2" role="status">
        <span className="sr-only">Loading plugins…</span>
        <Skeleton className="h-16 w-full" />
        <Skeleton className="h-16 w-full" />
      </div>
    );
  }
  if (market.loadError) {
    return (
      <div className="mt-3 grid justify-items-start gap-2 text-destructive" role="alert">
        <p className="m-0">Could not load the plugin catalog: {market.loadError}</p>
        <Button type="button" size="sm" variant="outline" onClick={market.reload}>
          Try again
        </Button>
      </div>
    );
  }
  const view = market.view;
  if (!view) return null;
  const reason = emptyReason(view);
  return (
    <>
      {market.actionError ? (
        <p className="mt-3 text-destructive" role="alert">
          {market.actionError}
        </p>
      ) : null}
      {view.builtins.length > 0 ? (
        <>
          <h2 className="mt-4 text-base">Built-in</h2>
          <p className="m-0 text-sm text-muted-foreground">Ship with fluid-coding. Switching one off removes it from this project.</p>
          <BuiltinList builtins={view.builtins} busyId={market.busyId} onToggle={market.setEnabled} />
        </>
      ) : null}
      <h2 className="mt-4 text-base">Catalog</h2>
      <p className="m-0 text-sm text-muted-foreground">{catalogLine(view)}</p>
      {reason ? (
        <EmptyState title="No plugins to show" detail={reason} />
      ) : (
        <ul className="m-0 mt-3 grid list-none gap-2.5 p-0" aria-label="Plugins">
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
