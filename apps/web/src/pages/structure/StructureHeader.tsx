import { Pill } from '../../components/Pill';
import { languageSummary, type Matrix } from './model';

interface HeaderProps {
  title: string;
  generation: string;
  rulesSource: 'file' | 'builtin' | undefined;
  languages: Matrix['languages'];
  /** One line about the working tree: what changed and what it reaches. */
  impact: string;
  placed: number;
}

/** Where the answer comes from: the rules in force, the languages and their tier, and the Model generation. */
export function StructureHeader({ title, generation, rulesSource, languages, impact, placed }: HeaderProps) {
  return (
    <header className="structure-head">
      <h2 className="structure-title">{title}</h2>
      <ul className="structure-facts" aria-label="Analysis details">
        <li><Pill tone="accent" title={rulesSource === 'file' ? '.structure/rules.toml' : 'Built-in rules of every language of the Model'}>rules: {rulesSource ?? 'unknown'}</Pill></li>
        {languages.map((report) => (
          <li key={report.language}>
            <Pill tone={report.tier === 'dedicated' ? 'good' : 'neutral'} title={report.tier === 'generic' ? 'Generic: Model containers as units, path-based layers' : 'Dedicated rules written for this language'}>
              {languageSummary(report)}
            </Pill>
          </li>
        ))}
        <li><Pill tone="muted">{placed.toLocaleString('en')} placed</Pill></li>
        <li><Pill tone="muted" title="Model generation">{generation}</Pill></li>
      </ul>
      <p className="structure-note structure-impact-line">{impact}</p>
    </header>
  );
}
