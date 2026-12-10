interface RepoRow {
  key: string;
  name: string;
  detail: string;
  extra: string;
}

/** Rows of `name · detail · extra`, shared by the repository and tool server lists. */
export function RepoList({ rows }: { rows: readonly RepoRow[] }) {
  return (
    <ul className="m-0 grid list-none gap-1.5 p-0">
      {rows.map((row) => (
        <li
          key={row.key}
          className="grid gap-x-3 gap-y-0.5 rounded-md border border-line-soft px-2.5 py-1.5 text-sm sm:grid-cols-[minmax(6rem,auto)_1fr_auto]"
        >
          <code className="break-words">{row.name}</code>
          <span className="min-w-0 font-mono break-all text-muted-foreground">{row.detail}</span>
          <span className="text-muted-foreground">{row.extra}</span>
        </li>
      ))}
    </ul>
  );
}
