interface AgentActivityProps {
  messages: string[];
  agent?: string;
}

export function AgentActivity({ messages, agent }: AgentActivityProps) {
  return (
    <section className="dock-section" aria-label="Agent facts">
      <div className="dock-section-head">
        <span className="dock-eyebrow">facts · from the agent</span>
        {agent ? <code>{agent}</code> : null}
      </div>
      {messages.length === 0 ? (
        <p className="panel-note">Run an agent to see its factual messages.</p>
      ) : (
        <div className="dock-body agent-activity">
          {messages.map((message, index) => (
            <p key={`${index}-${message.slice(0, 12)}`} className="dock-msg is-assistant">
              {message}
            </p>
          ))}
        </div>
      )}
    </section>
  );
}
