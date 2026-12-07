import { segments, type ProgressLine } from './shapes';

/** Review progress of a group: one bar of files, with the counts as text (never colour alone). */
export function ProgressBar({ progress }: { progress: ProgressLine }) {
  return (
    <div className="pr-progress">
      <div className="pr-bar" role="img" aria-label={progress.text}>
        {segments(progress.files).map(({ status, percent }) =>
          percent > 0 ? <span key={status} className="pr-seg" data-status={status} style={{ width: `${percent}%` }} /> : null,
        )}
      </div>
      <span className="pr-meta">{progress.text}</span>
    </div>
  );
}
