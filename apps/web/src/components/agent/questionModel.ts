import type { AgentQuestionItem, QuestionAnswer } from '@fluid-coding/contracts';

/** What the user chose for one question item: picked option values and typed custom text. */
export interface ItemSelection {
  picked: string[];
  custom: string;
}

export type Selections = Record<string, ItemSelection>;

const EMPTY: ItemSelection = { picked: [], custom: '' };

export function selectionOf(selections: Selections, key: string): ItemSelection {
  return selections[key] ?? EMPTY;
}

/** Picks an option: single choice replaces (and clears typed text), multiple toggles. */
export function pickOption(selections: Selections, item: AgentQuestionItem, value: string): Selections {
  const current = selectionOf(selections, item.key);
  if (!item.multiple) return { ...selections, [item.key]: { picked: [value], custom: '' } };
  const picked = current.picked.includes(value)
    ? current.picked.filter((v) => v !== value)
    : [...current.picked, value];
  return { ...selections, [item.key]: { ...current, picked } };
}

/** Types custom text: for a single choice it replaces any picked option. */
export function typeCustom(selections: Selections, item: AgentQuestionItem, text: string): Selections {
  const current = selectionOf(selections, item.key);
  const picked = item.multiple ? current.picked : [];
  return { ...selections, [item.key]: { picked, custom: text } };
}

/** The answer for one item, or null while it has none. Blank custom text does not count. */
export function itemAnswer(item: AgentQuestionItem, selections: Selections): string | string[] | null {
  const { picked, custom } = selectionOf(selections, item.key);
  const text = item.custom ? custom.trim() : '';
  if (item.multiple) {
    const all = text ? [...picked, text] : picked;
    return all.length > 0 ? all : null;
  }
  return picked[0] ?? (text || null);
}

export function isComplete(items: AgentQuestionItem[], selections: Selections): boolean {
  return items.every((item) => itemAnswer(item, selections) !== null);
}

/** Builds the payload, or null when an item is still unanswered. */
export function buildAnswer(
  questionId: string,
  items: AgentQuestionItem[],
  selections: Selections,
): QuestionAnswer | null {
  const answer: QuestionAnswer['answer'] = {};
  for (const item of items) {
    const value = itemAnswer(item, selections);
    if (value === null) return null;
    answer[item.key] = value;
  }
  return { questionId, answer };
}
