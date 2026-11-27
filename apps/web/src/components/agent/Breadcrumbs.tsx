/** The path from the conversation down to the sub-agent on screen. Each crumb but the last returns
 *  to that level. */
export function Breadcrumbs({ crumbs, onNavigate }: { crumbs: string[]; onNavigate: (depth: number) => void }) {
  const last = crumbs.length - 1;
  return (
    <nav className="run-breadcrumbs" aria-label="Sub-agent path">
      <ol>
        {crumbs.map((crumb, depth) => (
          <li key={`${depth}-${crumb}`} aria-current={depth === last ? 'step' : undefined}>
            {depth === last ? <span>{crumb}</span> : <button type="button" onClick={() => onNavigate(depth)}>{crumb}</button>}
          </li>
        ))}
      </ol>
    </nav>
  );
}
