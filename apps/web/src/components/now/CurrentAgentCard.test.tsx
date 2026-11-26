import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { mockNow } from '../../mock/now';
import { CurrentAgentCard } from './CurrentAgentCard';

const noop = () => undefined;
const nowMs = Date.parse('2026-11-25T10:08:00Z');

function render(agent: typeof mockNow.currentAgent, error: string | null) {
  return renderToStaticMarkup(
    <MemoryRouter>
      <CurrentAgentCard
        agent={agent}
        error={error}
        nowMs={nowMs}
        onOpenConversation={noop}
        onOpenDock={noop}
        onRetry={noop}
      />
    </MemoryRouter>,
  );
}

describe('CurrentAgentCard', () => {
  it('shows the empty state with an Open dock button when no run exists', () => {
    const html = render(null, null);
    expect(html).toContain('Current agent');
    expect(html).toContain('No agent run yet.');
    expect(html).toContain('Start a task or open the agent dock.');
    expect(html).toContain('Open dock');
    expect(html).not.toContain('Retry');
  });

  it('shows the error with a Retry button and keeps the title', () => {
    const html = render(null, 'Could not read the agent sessions.');
    expect(html).toContain('Current agent');
    expect(html).toContain('Could not read the agent sessions.');
    expect(html).toContain('Retry');
    expect(html).not.toContain('No agent run yet.');
  });

  it('shows the key fields, the idle age and the waiting link', () => {
    const html = render(mockNow.currentAgent, null);
    expect(html).toContain('Review the parser changes');
    expect(html).toContain('fake');
    expect(html).toContain('local:12');
    expect(html).toContain('propose');
    expect(html).toContain('last activity 3 min ago');
    expect(html).toContain('waiting on you');
    expect(html).toContain('href="#now-to-review"');
    expect(html).toContain('Open conversation');
    expect(html).not.toContain('Stop');
  });

  it('renders a done run as a plain pill without the review link', () => {
    const agent = mockNow.currentAgent && { ...mockNow.currentAgent, status: 'done' as const };
    const html = render(agent, null);
    expect(html).toContain('>done<');
    expect(html).not.toContain('href="#now-to-review"');
  });
});
