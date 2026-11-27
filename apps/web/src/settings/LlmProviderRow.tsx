import type { LlmProvider } from '@fluid-coding/contracts';
import { Pill } from '../components/Pill';
import { commandWithModel, providerModel } from './model';

interface LlmProviderRowProps {
  provider: LlmProvider;
  command: string;
  selected: boolean;
  onSelect(): void;
  onCommand(value: string): void;
}

export function LlmProviderRow({
  provider,
  command,
  selected,
  onSelect,
  onCommand,
}: LlmProviderRowProps) {
  return (
    <li className="llm-provider-row" data-provider={provider.id}>
      <label className="llm-provider-choice">
        <input
          type="radio"
          name="llm-provider"
          value={provider.id}
          checked={selected}
          onChange={onSelect}
        />
        <strong>{provider.label}</strong>
      </label>
      <Pill tone={provider.detected ? 'good' : 'muted'} dot mono={false}>
        {provider.detected ? 'Detected' : 'Not found'}
      </Pill>
      <div className="llm-provider-command">
        <input
          type="text"
          aria-label={`Command override for ${provider.label}`}
          value={command}
          onChange={(event) => onCommand(event.target.value)}
          spellCheck={false}
        />
        <span className="llm-provider-source">{provider.source}</span>
      </div>
      {provider.models.length > 0 && provider.modelsInstalled ? (
        <label className="llm-provider-model">
          <span>Installed model</span>
          <select
            aria-label={`Model for ${provider.label}`}
            value={providerModel(provider, command) ?? ''}
            onChange={(event) => onCommand(commandWithModel(provider, event.target.value))}
          >
            {provider.models.map((model) => (
              <option key={model} value={model}>
                {model}
              </option>
            ))}
          </select>
        </label>
      ) : null}
      {provider.detected && provider.path ? (
        <code className="llm-provider-path">{provider.path}</code>
      ) : null}
    </li>
  );
}
