import type { TagRow } from '../mock/data';

export type TagFilter = 'all' | 'accepted' | 'proposed' | 'orphaned' | 'rejected';
export type TagDecision = 'accepted' | 'rejected';
export type TagDisplayStatus = TagRow['status'] | 'rejected';

export interface TagView extends Omit<TagRow, 'status'> {
  status: TagDisplayStatus;
  baseStatus: TagRow['status'];
  decided: boolean;
}

export interface TaxonomyGroup {
  kind: string;
  values: { value: string; count: number }[];
}

const TAXONOMY_ORDER = ['layer', 'domain', 'concern'];

export function buildTagViews(
  rows: TagRow[],
  decisions: Record<string, TagDecision>,
): TagView[] {
  return rows.map((row) => {
    const decision = decisions[row.id];
    return {
      ...row,
      status: decision ?? row.status,
      baseStatus: row.status,
      decided: decision !== undefined,
    };
  });
}

export function tagCounts(rows: TagView[]): Record<TagFilter, number> {
  return rows.reduce<Record<TagFilter, number>>(
    (counts, row) => {
      counts.all += 1;
      counts[row.status] += 1;
      return counts;
    },
    { all: 0, accepted: 0, proposed: 0, orphaned: 0, rejected: 0 },
  );
}

export function filterTags(rows: TagView[], filter: TagFilter, query: string): TagView[] {
  const needle = query.trim().toLowerCase();
  return rows.filter((row) => {
    if (filter !== 'all' && row.status !== filter) return false;
    if (needle.length === 0) return true;
    const haystack = [
      row.target,
      row.kind,
      row.file,
      row.note ?? '',
      ...tagChips(row).map((chip) => `${chip.key}:${chip.value}`),
    ]
      .join(' ')
      .toLowerCase();
    return haystack.includes(needle);
  });
}

export function tagChips(row: Pick<TagRow, 'tags'>): { key: string; value: string }[] {
  return Object.entries(row.tags).flatMap(([key, raw]) => {
    const values = Array.isArray(raw) ? raw : [raw];
    return values.map((value) => ({ key, value }));
  });
}

export function taxonomySummary(rows: TagRow[]): TaxonomyGroup[] {
  const groups = new Map<string, Map<string, number>>();
  for (const row of rows) {
    for (const chip of tagChips(row)) {
      const values = groups.get(chip.key) ?? new Map<string, number>();
      values.set(chip.value, (values.get(chip.value) ?? 0) + 1);
      groups.set(chip.key, values);
    }
  }

  return [...groups.entries()]
    .sort(([a], [b]) => {
      const ai = TAXONOMY_ORDER.indexOf(a);
      const bi = TAXONOMY_ORDER.indexOf(b);
      return (ai === -1 ? 99 : ai) - (bi === -1 ? 99 : bi);
    })
    .map(([kind, values]) => ({
      kind,
      values: [...values.entries()]
        .map(([value, count]) => ({ value, count }))
        .sort((a, b) => b.count - a.count || a.value.localeCompare(b.value)),
    }));
}
