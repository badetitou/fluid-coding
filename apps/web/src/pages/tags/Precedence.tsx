/** The rule of precedence in one place, so every editor says the same thing (ADR-0070). */
export function Precedence() {
  return (
    <p className="tags-note">
      <b>Precedence.</b> Manual assignment &gt; your rules (first tag and first rule in list order) &gt; plugin-provided tags &gt;
      inherited from the container. An exclusion on a member removes the tag from it and stops inheritance below it. In an exclusive
      concept the first matching tag wins and the others are flagged as conflicts.
    </p>
  );
}
