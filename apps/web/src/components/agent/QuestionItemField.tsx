import type { AgentQuestionItem } from '@fluid-coding/contracts';
import { pickOption, selectionOf, typeCustom, type Selections } from './questionModel';

interface QuestionItemFieldProps {
  item: AgentQuestionItem;
  questionId: string;
  selections: Selections;
  disabled: boolean;
  onChange(next: Selections): void;
}

/** One question item: radio, checkbox or custom input. Shared by the dock and intake questions. */
export function QuestionItemField({ item, questionId, selections, disabled, onChange }: QuestionItemFieldProps) {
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
