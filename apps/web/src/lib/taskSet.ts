import type { TaskIntakeSetItem } from '@fluid-coding/contracts';

/** One line of the proposed set: the item and how far it is nested under its parent. */
export interface SetRow {
  item: TaskIntakeSetItem;
  depth: number;
}

/**
 * Parents before their children, otherwise the agent's order. Throws on a parent that is missing or
 * a cycle: the server rejects both, so reaching this is a bug, and creation must stop, not guess.
 */
export function setCreationOrder(items: TaskIntakeSetItem[]): TaskIntakeSetItem[] {
  const byRef = new Map(items.map((item) => [item.ref, item]));
  const placed = new Set<string>();
  const ordered: TaskIntakeSetItem[] = [];
  const place = (item: TaskIntakeSetItem, trail: Set<string>): void => {
    if (placed.has(item.ref)) return;
    if (trail.has(item.ref)) throw new Error(`the parent chain of '${item.ref}' loops`);
    trail.add(item.ref);
    if (item.parent) {
      const parent = byRef.get(item.parent);
      if (!parent) throw new Error(`the parent '${item.parent}' is not in the set`);
      place(parent, trail);
    }
    placed.add(item.ref);
    ordered.push(item);
  };
  items.forEach((item) => place(item, new Set()));
  return ordered;
}

/**
 * The set as the user reads it: each parent followed by its children, indented. Any item not
 * reached from a root is appended at depth 0, so the whole set is always shown.
 */
export function setRows(items: TaskIntakeSetItem[]): SetRow[] {
  const refs = new Set(items.map((item) => item.ref));
  const childrenOf = new Map<string, TaskIntakeSetItem[]>();
  for (const item of items) {
    if (item.parent && refs.has(item.parent)) {
      childrenOf.set(item.parent, [...(childrenOf.get(item.parent) ?? []), item]);
    }
  }
  const rows: SetRow[] = [];
  const seen = new Set<string>();
  const visit = (item: TaskIntakeSetItem, depth: number): void => {
    if (seen.has(item.ref)) return;
    seen.add(item.ref);
    rows.push({ item, depth });
    for (const child of childrenOf.get(item.ref) ?? []) visit(child, depth + 1);
  };
  items.filter((item) => !item.parent || !refs.has(item.parent)).forEach((item) => visit(item, 0));
  items.forEach((item) => visit(item, 0));
  return rows;
}

/**
 * The issue body, with the titles of the linked issues as a list. Linked issues have no native link
 * on the local board yet, so the body is the only place the relation is kept.
 */
export function setIssueBody(item: TaskIntakeSetItem, titles: Map<string, string>): string {
  const related = item.related.map((ref) => titles.get(ref)).filter((title): title is string => !!title);
  const base = item.body.trimEnd();
  if (related.length === 0) return base;
  const section = `## Related issues\n${related.map((title) => `- ${title}`).join('\n')}\n`;
  return base ? `${base}\n\n${section}` : section;
}

/** "3 issues · 2 child issues · 1 linked": the counts the card shows above the list. */
export function setSummary(items: TaskIntakeSetItem[]): string {
  const children = items.filter((item) => item.parent).length;
  const linked = items.filter((item) => item.related.length > 0).length;
  const parts = [`${items.length} ${items.length === 1 ? 'issue' : 'issues'}`];
  if (children > 0) parts.push(`${children} child ${children === 1 ? 'issue' : 'issues'}`);
  if (linked > 0) parts.push(`${linked} linked`);
  return parts.join(' · ');
}

/** The first non-empty line of a body, or '' when the body is blank. */
export function firstLine(body: string): string {
  return body.split('\n').map((line) => line.trim()).find((line) => line.length > 0) ?? '';
}
