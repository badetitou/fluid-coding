import { Link } from 'react-router-dom';

interface NowHeaderProps {
  title: string;
  refreshing: boolean;
}

export function NowHeader({ title, refreshing }: NowHeaderProps) {
  return (
    <header className="now-head">
      <div className="now-head-main">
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
