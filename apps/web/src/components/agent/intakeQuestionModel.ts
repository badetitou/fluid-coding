import type { TaskIntakeQuestion } from '@fluid-coding/contracts';
import { itemAnswer, isComplete, pickOption, typeCustom, type Selections } from './questionModel';

/** Selections keyed by question id: a turn can ask two cards whose item keys may repeat. */
export type IntakeSelections = Record<string, Selections>;

export function selectionsOf(selections: IntakeSelections, questionId: string): Selections {
  return selections[questionId] ?? {};
}

export function pickIntakeOption(
  selections: IntakeSelections,
  questionId: string,
  item: TaskIntakeQuestion['items'][number],
  value: string,
): IntakeSelections {
  return { ...selections, [questionId]: pickOption(selectionsOf(selections, questionId), item, value) };
}

export function typeIntakeCustom(
  selections: IntakeSelections,
  questionId: string,
  item: TaskIntakeQuestion['items'][number],
  text: string,
): IntakeSelections {
  return { ...selections, [questionId]: typeCustom(selectionsOf(selections, questionId), item, text) };
}

/** True when every item of every card has an answer. An empty question turn is not complete. */
export function intakeAnswerComplete(questions: TaskIntakeQuestion[], selections: IntakeSelections): boolean {
  return questions.length > 0 && questions.every((question) =>
    question.items.length > 0 && isComplete(question.items, selectionsOf(selections, question.id)));
}

function answerText(item: TaskIntakeQuestion['items'][number], value: string | string[]): string {
  const values = Array.isArray(value) ? value : [value];
  return values
    .map((entry) => {
      const text = entry.trim();
      const option = item.options.find((candidate) => candidate.value === text);
      return option?.label.trim() || text;
    })
    .filter((text) => text.length > 0)
    .join(', ');
}

/**
 * Formats the choices as the user turn appended to the intake transcript. Option values are shown
 * as their labels so a later run reads what the user picked, not an internal id.
 */
export function formatIntakeAnswer(
  questions: TaskIntakeQuestion[],
  selections: IntakeSelections,
): string | null {
  if (!intakeAnswerComplete(questions, selections)) return null;
  const lines = questions.flatMap((question) => question.items.map((item) => {
    const value = itemAnswer(item, selectionsOf(selections, question.id));
    if (value === null) return '';
    const label = (item.header || item.question).trim();
    return `${label}: ${answerText(item, value)}`;
  })).filter((line) => line.length > 0);
  return lines.length > 0 ? `Answers:\n${lines.join('\n')}` : null;
}
