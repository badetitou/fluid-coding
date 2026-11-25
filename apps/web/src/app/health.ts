/** Minimal, validated view of `/api/health` used by the status bar. */
export interface HealthSnapshot {
  dataSource: 'real' | 'demo';
  generation: string;
  warnings: string[];
  projectId: string | null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function parseHealth(value: unknown): HealthSnapshot | null {
  if (!isRecord(value)) return null;
  const { dataSource, generation, warnings, projectId } = value;
  if (dataSource !== 'real' && dataSource !== 'demo') return null;
  if (typeof generation !== 'string') return null;
  if (!Array.isArray(warnings) || !warnings.every((item) => typeof item === 'string')) return null;
  if (projectId !== null && typeof projectId !== 'string') return null;
  return { dataSource, generation, warnings, projectId };
}
