import { describe, expect, it } from 'vitest';
import type { TaskIntakeQuestion } from '@fluid-coding/contracts';
import {
  formatIntakeAnswer, intakeAnswerComplete, pickIntakeOption, typeIntakeCustom,
} from './intakeQuestionModel';

const questions: TaskIntakeQuestion[] = [{
  id: 'q1',
  items: [
    {
      key: 'screen', header: 'Screen', question: 'Where should the button live?',
      multiple: true, custom: true,
      options: [
        { value: 'board', label: 'Task board', description: '' },
        { value: 'home', label: 'Now', description: '' },
      ],
    },
    {
      key: 'format', header: 'Format', question: 'Which format?',
      multiple: false, custom: false,
      options: [
        { value: 'csv', label: 'CSV', description: '' },
        { value: 'tsv', label: 'TSV', description: '' },
      ],
    },
  ],
}];

const selections = {
  q1: {
    screen: { picked: ['board', 'home'], custom: 'Mobile' },
    format: { picked: ['csv'], custom: '' },
  },
};

describe('intake question answer model (#111)', () => {
  it('formats option labels and custom text as a truthful user turn', () => {
    expect(formatIntakeAnswer(questions, selections)).toBe(
      'Answers:\nScreen: Task board, Now, Mobile\nFormat: CSV',
    );
  });

  it('stays incomplete until every item of every card is answered', () => {
    expect(intakeAnswerComplete(questions, {})).toBe(false);
    expect(formatIntakeAnswer(questions, {})).toBeNull();
    const partial = { q1: { ...selections.q1, format: { picked: [], custom: '' } } };
    expect(formatIntakeAnswer(questions, partial)).toBeNull();
    const second: TaskIntakeQuestion = {
      id: 'q2',
      items: [{
        key: 'screen', header: 'Scope', question: 'What is in scope?', multiple: false, custom: false,
        options: [{ value: 'small', label: 'Small', description: '' }],
      }],
    };
    expect(formatIntakeAnswer([...questions, second], selections)).toBeNull();
  });

  it('uses the header or the question as the answer label', () => {
    const unnamed: TaskIntakeQuestion = {
      id: 'q3',
      items: [{
        key: 'why', header: '', question: 'Why?', multiple: false, custom: true,
        options: [{ value: 'a', label: 'A', description: '' }],
      }],
    };
    expect(formatIntakeAnswer([unnamed], {
      q3: { why: { picked: [], custom: ' Because.' } },
    })).toBe('Answers:\nWhy?: Because.');
  });

  it('namespaces selections by question id and keeps multiple and custom rules', () => {
    const item = questions[0]!.items[0]!;
    const picked = pickIntakeOption({}, 'q1', item, 'board');
    expect(picked.q1!.screen!.picked).toEqual(['board']);
    expect(pickIntakeOption(picked, 'q1', item, 'home').q1!.screen!.picked).toEqual(['board', 'home']);
    expect(pickIntakeOption(picked, 'q1', item, 'board').q1!.screen!.picked).toEqual([]);
    expect(typeIntakeCustom(picked, 'q1', item, 'Mobile').q1!.screen).toEqual({ picked: ['board'], custom: 'Mobile' });
    const single = questions[0]!.items[1]!;
    expect(typeIntakeCustom(picked, 'q1', single, 'PDF').q1!.format).toEqual({ picked: [], custom: 'PDF' });
  });
});
