import type { TaxonomyGroup } from '../lib/tags';

export function TaxonomySummary({ groups }: { groups: TaxonomyGroup[] }) {
  return (
    <div className="taxonomy">
      {groups.map((group) => (
        <div key={group.kind} className="taxonomy-group">
          <h3>{group.kind}</h3>
          <div className="taxonomy-values">
            {group.values.map((value) => (
              <span key={value.value} className="taxonomy-chip">
                <span>{value.value}</span>
                <b>{value.count}</b>
              </span>
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}
