import { miller } from '../mock/data';
import type { MillerSelection } from '../lib/code';

interface MillerColumnsProps {
  selection: MillerSelection;
  onSelect: (next: MillerSelection) => void;
}

function Tags({ values }: { values: string[] }) {
  return <span className="miller-tags">{values.join(' · ')}</span>;
}

export function MillerColumns({ selection, onSelect }: MillerColumnsProps) {
  return (
    <div className="miller">
      <section className="miller-col" aria-label="Packages">
        <header className="miller-head">
          <span>packages</span>
          <span>{miller.packages.length}</span>
        </header>
        <ul className="miller-list">
          {miller.packages.map((pkg) => (
            <li key={pkg.name}>
              <button
                type="button"
                className="miller-item"
                aria-pressed={selection.package === pkg.name}
                onClick={() => onSelect({ ...selection, package: pkg.name })}
              >
                <span className="miller-name">{pkg.name}</span>
                <span className="miller-count">{pkg.count}</span>
              </button>
            </li>
          ))}
        </ul>
      </section>

      <section className="miller-col" aria-label="Classes">
        <header className="miller-head">
          <span>classes</span>
          <span>{miller.classes.length}</span>
        </header>
        <ul className="miller-list">
          {miller.classes.map((item) => (
            <li key={item.name}>
              <button
                type="button"
                className="miller-item"
                aria-pressed={selection.className === item.name}
                onClick={() => onSelect({ ...selection, className: item.name })}
              >
                <span className="miller-name">{item.name}</span>
                <Tags values={item.tags} />
              </button>
            </li>
          ))}
        </ul>
      </section>

      <section className="miller-col" aria-label="Methods">
        <header className="miller-head">
          <span>methods</span>
          <span>{miller.methods.length}</span>
        </header>
        <ul className="miller-list">
          {miller.methods.map((item) => (
            <li key={item.name}>
              <button
                type="button"
                className="miller-item"
                aria-pressed={selection.method === item.name}
                onClick={() => onSelect({ ...selection, method: item.name })}
              >
                <span className="miller-name">{item.name}()</span>
                <Tags values={item.tags} />
              </button>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
