import { Link } from 'react-router-dom';

interface NowHeaderProps {
  title: string;
  refreshing: boolean;
  /** Chat view: the Now-only links give way to the back control. */
  chat?: boolean;
  onBack?: () => void;
}

export function NowHeader({ title, refreshing, chat = false, onBack }: NowHeaderProps) {
  return (
    <header className="now-head">
      <div className="now-head-main">
        <h1 className="now-title" tabIndex={-1}>{title}</h1>
      </div>
      {chat ? (
        <button type="button" className="btn now-back" onClick={onBack} aria-label="Back to Now">
          ← Back to Now
        </button>
      ) : null}
      <div className="now-head-side" hidden={chat}>
        {refreshing ? (
          <span className="now-refresh" role="status">
            <span className="now-spinner" aria-hidden="true" />
            Refreshing
          </span>
        ) : null}
        <Link className="btn" to="/changes">
          Open change review
        </Link>
        <Link className="btn" to="/tasks">
          Tasks board
        </Link>
      </div>
    </header>
  );
}
