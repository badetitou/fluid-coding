import { Icon } from '../Icon';

export function ChatWelcome() {
  return (
    <section className="chat-welcome">
      <div className="welcome-orb" aria-hidden="true"><Icon name="sparkle" size={22} /></div>
      <h2>What are we building?</h2>
      <p>Ask questions, work through an issue, or review a change with your repository in context.</p>
    </section>
  );
}
