interface ChatWelcomeProps { onPrompt(value: string): void; }

const starters = [
  { icon: '◉', title: 'Work on an issue', detail: 'Plan and implement a tracked task', prompt: 'Help me understand and implement issue ' },
  { icon: '⌁', title: 'Review changes', detail: 'Find bugs, risks, and missing tests', prompt: 'Review my current changes. Prioritize correctness and regressions.' },
  { icon: '◇', title: 'Explain code', detail: 'Understand a file or architecture', prompt: 'Explain how this code works and where its main boundaries are.' },
  { icon: '✓', title: 'Generate tests', detail: 'Cover behavior and edge cases', prompt: 'Add focused tests for the current change, including important edge cases.' },
];

export function ChatWelcome({ onPrompt }: ChatWelcomeProps) {
  return (
    <section className="chat-welcome">
      <div className="welcome-orb" aria-hidden="true">✦</div>
      <h2>What are we building?</h2>
      <p>Ask questions, work through an issue, or review a change with your repository in context.</p>
      <div className="starter-grid">
        {starters.map((starter) => (
          <button key={starter.title} type="button" onClick={() => onPrompt(starter.prompt)}>
            <span className="starter-icon" aria-hidden="true">{starter.icon}</span>
            <span><strong>{starter.title}</strong><small>{starter.detail}</small></span>
          </button>
        ))}
      </div>
      <p className="welcome-hint"><kbd>@</kbd> add context <kbd>/</kbd> use a command</p>
    </section>
  );
}
