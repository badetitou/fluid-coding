import { useState } from 'react';
import { generation, apiMode } from '../api/client';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import type { PillTone } from '../components/Pill';
import { budgets, storageLayout } from '../lib/settings';
import { languages, repo } from '../mock/data';

const languageTone: Record<string, PillTone> = {
  indexed: 'good',
  available: 'muted',
  'not-running': 'warn',
};

export function SettingsPage() {
  const [copied, setCopied] = useState(false);

  const copyPath = () => {
    if (!navigator.clipboard) return;
    void navigator.clipboard
      .writeText(repo.root)
      .then(() => setCopied(true))
      .catch(() => setCopied(false));
  };

  return (
    <div className="page">
      <PageHeader
        eyebrow="settings · local workspace"
        title="Workspace"
        description="The repository is the source of truth. Caches are disposable; tags, views and rules are plain files under .fluid/."
        actions={<Pill tone="accent" dot>{apiMode === 'mock' ? 'demo data' : 'server connected'}</Pill>}
      />

      <div className="settings-grid">
        <Panel title="Repository" subtitle="workspace root">
          <div className="repo-path">
            <code>{repo.root}</code>
            <button type="button" className="btn btn-small" onClick={copyPath}>
              {copied ? 'Copied' : 'Copy path'}
            </button>
          </div>
          <dl className="kv-list">
            <div className="kv">
              <dt>branch</dt>
              <dd>
                <code>{repo.branch}</code> · +{repo.ahead} ahead of <code>{repo.base}</code>
              </dd>
            </div>
            <div className="kv">
              <dt>index</dt>
              <dd>
                <Pill tone="good" dot>
                  {repo.index}
                </Pill>
              </dd>
            </div>
            <div className="kv">
              <dt>generation</dt>
              <dd>
                <code>{generation}</code>
              </dd>
            </div>
            <div className="kv">
              <dt>workspace server</dt>
              <dd>127.0.0.1:4200 · offline in demo</dd>
            </div>
            <div className="kv">
              <dt>web port</dt>
              <dd>127.0.0.1:4100</dd>
            </div>
          </dl>
        </Panel>

        <Panel title="Languages" subtitle="providers feeding the graph">
          <ul className="language-list">
            {languages.map((language) => (
              <li key={language.id} className="language-row">
                <div className="language-name">
                  <strong>{language.label}</strong>
                  <span>{language.detail}</span>
                </div>
                <Pill tone="muted">{language.mode}</Pill>
                <Pill tone={languageTone[language.status] ?? 'neutral'} dot>
                  {language.status}
                </Pill>
              </li>
            ))}
          </ul>
          <p className="panel-note">
            TypeScript is indexed in this fixture. Java runs SCIP on demand. Pharo stays live through
            PLexus and is not running here.
          </p>
        </Panel>

        <Panel
          title="Performance budgets"
          subtitle="FAF · release gates"
          actions={<Pill tone="warn">not measured</Pill>}
        >
          <div className="budget-table">
            <div className="budget-head" aria-hidden="true">
              <span>path</span>
              <span>budget</span>
              <span>measured</span>
            </div>
            {budgets.map((budget) => (
              <div key={budget.path} className="budget-row">
                <span>{budget.path}</span>
                <code>{budget.budget}</code>
                <span className="budget-measured">{budget.measured}</span>
              </div>
            ))}
          </div>
          <p className="panel-note">
            A regression is a bug. The harness and criterion benches are still pending, so every row
            stays honestly unmeasured.
          </p>
        </Panel>

        <Panel title="Storage layout" subtitle=".fluid/ is versioned · caches are gitignored" flush>
          <ul className="storage-list">
            {storageLayout.map((entry) => (
              <li key={entry.path} className="storage-row">
                <span className={`storage-mark is-${entry.kind}`} aria-hidden="true" />
                <div className="storage-main">
                  <code>{entry.path}</code>
                  <span>{entry.detail}</span>
                </div>
                <Pill tone={entry.kind === 'source' ? 'accent' : 'muted'}>
                  {entry.kind === 'source' ? 'source' : 'cache'}
                </Pill>
              </li>
            ))}
          </ul>
        </Panel>
      </div>
    </div>
  );
}
