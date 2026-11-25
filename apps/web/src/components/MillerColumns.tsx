import type { Miller } from '@fluid-coding/contracts';
import type { MillerSelection } from '../lib/code';

interface MillerColumnsProps {
  listing: Miller;
  selection: MillerSelection;
  onSelect: (next: MillerSelection) => void;
}

function Tags({ values }: { values: string[] }) {
  return <span className="miller-tags">{values.join(' · ')}</span>;
}

export function MillerColumns({ listing, selection, onSelect }: MillerColumnsProps) {
  const activePackage = listing.selectedPackage;
  const activeClass = listing.selectedClass;
  return (
    <div className="miller">
      <section className="miller-col" aria-label="Packages">
        <header className="miller-head">
          <span>packages</span>
          <span>{listing.packages.length}</span>
        </header>
        <ul className="miller-list">
          {listing.packages.map((pkg) => (
            <li key={pkg.name}>
              <button
                type="button"
                className="miller-item"
                aria-pressed={activePackage === pkg.name}
                onClick={() => onSelect({ package: pkg.name, classKey: null, method: null })}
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
          <span>{listing.classes.length}</span>
        </header>
        <ul className="miller-list">
          {listing.classes.map((item) => (
            <li key={item.key}>
              <button
                type="button"
                className="miller-item"
                aria-pressed={activeClass === item.key}
                onClick={() =>
                  onSelect({ package: activePackage, classKey: item.key, method: null })
                }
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
          <span>{listing.methods.length}</span>
        </header>
        <ul className="miller-list">
          {listing.methods.map((item) => (
            <li key={item.key}>
              <button
                type="button"
                className="miller-item"
                aria-pressed={selection.method === item.key}
                onClick={() =>
                  onSelect({ package: activePackage, classKey: activeClass, method: item.key })
                }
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
