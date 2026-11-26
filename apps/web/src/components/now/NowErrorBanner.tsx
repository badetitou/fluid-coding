interface NowErrorBannerProps {
  message: string;
  onRetry: () => void;
}

/** Whole-request failure: shown instead of the cards when `/api/now` has no data to fall back on. */
export function NowErrorBanner({ message, onRetry }: NowErrorBannerProps) {
  return (
    <div className="now-banner" role="alert">
      <div className="now-banner-text">
        <strong>Could not load /api/now</strong>
        <p>{message}</p>
      </div>
      <button type="button" className="btn" onClick={onRetry}>
        Retry
      </button>
    </div>
  );
}
