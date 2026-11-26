import { useState } from 'react';
import type { FileChange } from '../mock/data';
import { tokenizeLine } from '../lib/codeTokens';
import type { PillTone } from './Pill';
import { Pill } from './Pill';

const statusTone: Record<FileChange['status'], PillTone> = {
  added: 'good',
  modified: 'warn',
  deleted: 'danger',
};

/** Pure line rendering: `wrap` switches the shared scroll width to soft-wrapped lines. */
export function DiffContent({ file, wrap }: { file: FileChange; wrap: boolean }) {
  return (
    <div className={wrap ? 'diff-content is-wrapped' : 'diff-content'}>
      {file.lines.map((line, index) => {
        if (line.kind === 'hunk') {
          return (
            <div key={`hunk:${index}`} className="diff-hunk">
              {line.text}
            </div>
          );
        }
        return (
          <div key={`${line.kind}:${index}`} className={`diff-line ${line.kind}`}>
            <span className="diff-num" aria-hidden="true">
              {line.old ?? ''}
            </span>
            <span className="diff-num" aria-hidden="true">
              {line.new ?? ''}
            </span>
            <span className="diff-sign" aria-hidden="true">
              {line.kind === 'add' ? '+' : line.kind === 'del' ? '−' : ' '}
            </span>
            <code className="diff-code">
              {tokenizeLine(line.text).map((token, tokenIndex) => (
                <span key={tokenIndex} className={`tok tok-${token.kind}`}>
                  {token.text}
                </span>
              ))}
            </code>
          </div>
        );
      })}
    </div>
  );
}

export function DiffView({ file }: { file: FileChange }) {
  const [wrap, setWrap] = useState(false);

  return (
    <section className="diff" aria-label={`Unified diff for ${file.path}`}>
      <header className="diff-head">
        <div className="diff-path">
          <code>{file.path}</code>
          <Pill tone={statusTone[file.status]}>{file.status}</Pill>
        </div>
        <div className="diff-totals">
          <span className="diff-add">+{file.additions}</span>
          <span className="diff-del">−{file.deletions}</span>
        </div>
        <div className="segmented diff-layout" role="group" aria-label="Diff line layout">
          <button type="button" aria-pressed={!wrap} onClick={() => setWrap(false)}>
            Scroll
          </button>
          <button type="button" aria-pressed={wrap} onClick={() => setWrap(true)}>
            Wrap
          </button>
        </div>
      </header>
      <div className="diff-body">
        <DiffContent file={file} wrap={wrap} />
      </div>
    </section>
  );
}
