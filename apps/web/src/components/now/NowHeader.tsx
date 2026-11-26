import { Link } from 'react-router-dom';

interface NowHeaderProps {
  eyebrow: string;
  title: string;
  refreshing: boolean;
}

export function NowHeader({ eyebrow, title, refreshing }: NowHeaderProps) {
  return (
    <header className="now-head">
      <div className="now-head-main">
        <p className="now-eyebrow">
          <span className="now-dot" aria-hidden="true" />
          {eyebrow}
        </p>
        <h1 className="now-title">{title}</h1>
      </div>
      <div className="now-head-side">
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
