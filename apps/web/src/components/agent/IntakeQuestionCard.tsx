import { Button } from '@/components/ui/button';
import { useState } from 'react';
import type { TaskIntakeQuestion } from '@fluid-coding/contracts';
import { formatIntakeAnswer, selectionsOf, type IntakeSelections } from './intakeQuestionModel';
import { QuestionItemField } from './QuestionItemField';

interface IntakeQuestionCardProps {
  questions: TaskIntakeQuestion[];
  /** The answer is being sent: keep the choices visible but frozen. */
  disabled?: boolean;
  onSubmit(answer: string): void;
}

/** Contract-based questions for task intake: one submit for all cards, disabled until complete. */
export function IntakeQuestionCard({ questions, disabled = false, onSubmit }: IntakeQuestionCardProps) {
  const [selections, setSelections] = useState<IntakeSelections>({});
  const answer = formatIntakeAnswer(questions, selections);
  if (questions.length === 0) return null;

  return (
    <form className="question-card intake-question-card" aria-label="Answer the agent's questions"
      onSubmit={(event) => {
        event.preventDefault();
        if (answer && !disabled) onSubmit(answer);
      }}>
      {questions.map((question) => (
        <section className="intake-question" key={question.id}>
          {question.items.map((item) => (
            <QuestionItemField key={item.key} item={item} questionId={question.id}
              selections={selectionsOf(selections, question.id)} disabled={disabled}
              onChange={(next) => setSelections((current) => ({ ...current, [question.id]: next }))} />
          ))}
        </section>
      ))}
      <Button type="submit" size="sm" className="justify-self-start" disabled={disabled || answer === null}>
        {disabled ? 'Sending…' : 'Send answer'}
      </Button>
    </form>
  );
}
