/** The welcome title says "back" only when at least one project is known; loading or empty reads as a first visit. */
export function welcomeTitle(projectCount: number | null): string {
  return projectCount !== null && projectCount > 0 ? 'Welcome back' : 'Welcome to fluid-coding';
}
