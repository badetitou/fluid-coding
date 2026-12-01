/** Setup has no shell, so it carries its own way out: Home when a project exists, else the welcome card. */
export function setupBackTarget(hasProject: boolean): string {
  return hasProject ? '/' : '/welcome';
}
