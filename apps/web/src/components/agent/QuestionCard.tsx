import { Button } from '@/components/ui/button';
import { useState } from 'react';
import type { AgentQuestion } from '@fluid-coding/contracts';
import { codingApi } from '../../api/coding';
import { buildAnswer, type Selections } from './questionModel';
import { QuestionItemField } from './QuestionItemField';

interface QuestionCardProps {
  conversationId: string;
  question: AgentQuestion;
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
        <QuestionItemField key={item.key} item={item} questionId={question.id} selections={selections}
          disabled={sending || closed} onChange={setSelections} />
      ))}
      {closed ? <p className="question-note" role="status">This question is no longer open.</p> : null}
      {error ? <p className="question-error" role="alert">{error} Your answers are kept; try again.</p> : null}
      <Button type="submit" size="sm" className="justify-self-start" disabled={!answer || sending || closed}>
        {sending ? 'Sending…' : 'Submit answer'}
      </Button>
    </form>
  );
}
