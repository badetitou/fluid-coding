/** Validated view of `/api/health`, the server's own account of the loaded workspace. */
export interface HealthSnapshot {
  status: string;
  service: string;
  version: string;
  contract: number;
  dataSource: 'real' | 'demo';
  generation: string;
  projectId: string | null;
  projectCount: number;
  warnings: string[];
  tasks: number;
  /** Counted from the server's `changedFiles` path list. */
  changedFileCount: number;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isCount(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 0;
}

export function parseHealth(value: unknown): HealthSnapshot | null {
  if (!isRecord(value)) return null;
  const {
    status,
    service,
    version,
    contract,
    dataSource,
    generation,
    projectId,
    projectCount,
    warnings,
    tasks,
    changedFiles: changedFilePaths,
  } = value;
  if (typeof status !== 'string' || typeof service !== 'string' || typeof version !== 'string') return null;
  if (
    !isCount(contract) ||
    !isCount(projectCount) ||
    !isCount(tasks)
  ) {
    return null;
  }
  if (
    !Array.isArray(changedFilePaths) ||
    !changedFilePaths.every((path) => typeof path === 'string')
  ) {
    return null;
  }
  if (dataSource !== 'real' && dataSource !== 'demo') return null;
  if (typeof generation !== 'string') return null;
  if (!Array.isArray(warnings) || !warnings.every((item) => typeof item === 'string')) return null;
  if (projectId !== null && typeof projectId !== 'string') return null;
  return {
    status,
    service,
    version,
    contract,
    dataSource,
    generation,
    projectId,
    projectCount,
    warnings,
    tasks,
    changedFileCount: changedFilePaths.length,
  };
}
