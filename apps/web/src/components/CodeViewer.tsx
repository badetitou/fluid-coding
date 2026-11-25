import { useWorkspace } from '../app/WorkspaceDataProvider';
import { tokenizeLine } from '../lib/codeTokens';
import { Pill } from './Pill';

interface CodeViewerProps {
  path: string;
  tags: string[];
  lines: { n: number; text: string }[];
}

export function CodeViewer({ path, tags, lines }: CodeViewerProps) {
  const { repo } = useWorkspace();
  const vscodeHref = repo.root !== null ? `vscode://file${repo.root}/${path}` : undefined;

  return (
    <section className="code-viewer" aria-label={`Read-only source of ${path}`}>
      <header className="code-head">
        <div className="code-path">
          <span className="code-dot" aria-hidden="true" />
          <code>{path}</code>
          <Pill tone="muted">read-only</Pill>
        </div>
        <a
          className="btn btn-small"
          href={vscodeHref}
          title="Open the local file in VS Code (desktop app required)"
        >
          Open in VS Code
        </a>
      </header>
      {tags.length > 0 ? (
        <div className="code-tagbar" aria-label="Tags on this method">
          <span className="code-tagbar-label">tags</span>
          {tags.map((tag) => (
            <span key={tag} className="tag-chip">
              {tag}
            </span>
          ))}
        </div>
      ) : null}
      <div className="code-body">
        {lines.map((line) => (
          <div key={line.n} className="code-line">
            <span className="code-gutter" aria-hidden="true">
              {line.n}
            </span>
            <code className="code-text">
              {tokenizeLine(line.text).map((token, index) => (
                <span key={index} className={`tok tok-${token.kind}`}>
                  {token.text}
                </span>
              ))}
            </code>
          </div>
        ))}
      </div>
      <footer className="code-foot">
        <span>{lines.length} lines</span>
      </footer>
    </section>
  );
}
