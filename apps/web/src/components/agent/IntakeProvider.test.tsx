import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { IntakeProvider, useIntake } from './IntakeProvider';
import { AttachmentsProvider } from './AttachmentsProvider';

function Probe() {
  const intake = useIntake();
  return <p>{intake.phase}:{intake.messages.length}</p>;
}

describe('IntakeProvider', () => {
  it('gives the panel one controller that starts idle and empty', () => {
    expect(renderToStaticMarkup(
      <AttachmentsProvider><IntakeProvider><Probe /></IntakeProvider></AttachmentsProvider>,
    )).toContain('idle:0');
  });

  it('refuses to be used without a provider, so state cannot silently live in the panel', () => {
    expect(() => renderToStaticMarkup(<Probe />)).toThrow(/IntakeProvider/);
  });
});
