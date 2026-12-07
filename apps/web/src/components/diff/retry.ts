/**
 * Runs `attempt` on animation frames until it returns true or `frames` frames passed. Returns a cancel.
 * The scheduler is a parameter so the logic is testable without a browser.
 */
export function retryOnFrames(
  attempt: () => boolean,
  frames: number,
  schedule: (run: () => void) => number = (run) => requestAnimationFrame(run),
  cancel: (id: number) => void = (id) => cancelAnimationFrame(id),
): () => void {
  let id = 0;
  let left = frames;
  const step = () => {
    if (attempt() || --left <= 0) return;
    id = schedule(step);
  };
  id = schedule(step);
  return () => cancel(id);
}
