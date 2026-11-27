import { useState } from 'react';
import type { AgentQuestion, AgentQuestionItem } from '@fluid-coding/contracts';
import { codingApi } from '../../api/coding';
import { buildAnswer, pickOption, selectionOf, typeCustom, type Selections } from './questionModel';

interface QuestionCardProps {
  conversationId: string;
  question: AgentQuestion;
}

interface ItemFieldProps {
  item: AgentQuestionItem;
  questionId: string;
  selections: Selections;
  disabled: boolean;
  onChange(next: Selections): void;
}

function ItemField({ item, questionId, selections, disabled, onChange }: ItemFieldProps) {
  const { picked, custom } = selectionOf(selections, item.key);
  const name = `${questionId}-${item.key}`;
  return (
    <fieldset className="question-item" disabled={disabled}>
      <legend><strong>{item.header}</strong> {item.question}</legend>
      {item.options.map((option) => (
        <label key={option.value} className="question-option">
          <input type={item.multiple ? 'checkbox' : 'radio'} name={name} checked={picked.includes(option.value)}
            onChange={() => onChange(pickOption(selections, item, option.value))} />
          <span>{option.label}{option.description ? <small>{option.description}</small> : null}</span>
        </label>
      ))}
      {item.custom ? (
        <input type="text" className="question-custom" value={custom} placeholder="Type your own answer"
          aria-label={`Your own answer: ${item.header}`}
          onChange={(event) => onChange(typeCustom(selections, item, event.target.value))} />
      ) : null}
    </fieldset>
  );
}

/** Asks the user the question a running agent waits on, and sends the answer back. */
export function QuestionCard({ conversationId, question }: QuestionCardProps) {
  const [selections, setSelections] = useState<Selections>({});
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [closed, setClosed] = useState(false);
  const answer = buildAnswer(question.id, question.items, selections);

  async function submit() {
    if (!answer || sending) return;
    setSending(true);
    setError(null);
    try {
      const response = await codingApi.answerAgentQuestion(conversationId, answer);
      if (!response.answered) setClosed(true);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'The answer could not be sent.');
    } finally {
      setSending(false);
    }
  }

  return (
    <form className="question-card" aria-label="The agent asks a question"
      onSubmit={(event) => { event.preventDefault(); void submit(); }}>
      {question.items.map((item) => (
        <ItemField key={item.key} item={item} questionId={question.id} selections={selections}
          disabled={sending || closed} onChange={setSelections} />
      ))}
      {closed ? <p className="question-note" role="status">This question is no longer open.</p> : null}
      {error ? <p className="question-error" role="alert">{error} Your answers are kept; try again.</p> : null}
      <button type="submit" className="question-submit" disabled={!answer || sending || closed}>
        {sending ? 'Sending…' : 'Submit answer'}
      </button>
    </form>
  );
}
