import type { TagProviderStatus } from '@fluid-coding/contracts';
import { computedAgo } from './model';

interface ProviderBannerProps {
  provider: TagProviderStatus;
  now: number;
}

/** What a reader of a provided concept or tag must know about its provider's last run. */
export function ProviderBanner({ provider, now }: ProviderBannerProps) {
  const ago = computedAgo(provider.computedAt, now);
  switch (provider.state) {
    case 'failed':
      return (
        <p className="tags-error" role="alert">
          {provider.label} failed on its last run; these tags are stale (computed {ago}). Other concepts are unaffected.
        </p>
      );
    case 'disabled':
      return <p className="tags-note">{provider.label} is disabled: its tags are listed but not applied.</p>;
    case 'idle':
      return <p className="tags-warn">{provider.label} has not computed yet. Recompute to apply its tags.</p>;
    case 'ok':
      return (
        <p className="tags-hint">
          Provided by {provider.label} (<code>{provider.id}</code>), computed {ago}.
        </p>
      );
  }
}
