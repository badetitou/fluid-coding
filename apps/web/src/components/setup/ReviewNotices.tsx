interface ReviewNoticesProps {
  warnings: string[];
  questions: string[];
}

export function ReviewNotices({ warnings, questions }: ReviewNoticesProps) {
  if (!warnings.length && !questions.length) {
    return <p className="panel-note">No open questions or warnings.</p>;
  }
  return (
    <div className="run-form">
      {questions.length ? (
        <section className="brief-tags" aria-label="Open questions">
          <p className="eyebrow">Questions to confirm</p>
          <ul className="risk-factors">
            {questions.map((question) => (
              <li key={question}>{question}</li>
            ))}
          </ul>
        </section>
      ) : null}
      {warnings.length ? (
        <section className="brief-risk" aria-label="Warnings">
          <p className="eyebrow">Warnings</p>
          <ul className="risk-factors">
            {warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </section>
      ) : null}
    </div>
  );
}
