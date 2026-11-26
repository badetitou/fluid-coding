/** URL state for the analysis route. Presentation-only; the server owns graph semantics. */

export const MAX_ANALYSIS_IDS = 20;
const SAFE_ID = /^[A-Za-z0-9._:/-]{1,160}$/;

export interface AnalysisQuery {
  ids: string[];
  expand: string[];
  selected: string | null;
}

export function parseIdList(value: string | null, max: number): string[] {
  if (!value) return [];
  const result: string[] = [];
  for (const part of value.split(',')) {
    const id = part.trim();
    if (!SAFE_ID.test(id) || result.includes(id)) continue;
    result.push(id);
    if (result.length === max) break;
  }
  return result;
}

export function parseAnalysisQuery(params: URLSearchParams): AnalysisQuery {
  const ids = parseIdList(params.get('ids'), MAX_ANALYSIS_IDS);
  const selected = params.get('selected');
  return {
    ids,
    expand: parseIdList(params.get('expand'), MAX_ANALYSIS_IDS),
    selected: selected && SAFE_ID.test(selected) ? selected : null,
  };
}

export function analysisParams(query: AnalysisQuery): URLSearchParams {
  const params = new URLSearchParams();
  if (query.ids.length) params.set('ids', query.ids.join(','));
  if (query.expand.length) params.set('expand', query.expand.join(','));
  if (query.selected) params.set('selected', query.selected);
  return params;
}

export function toggleExpand(query: AnalysisQuery, spanId: string): AnalysisQuery {
  if (!SAFE_ID.test(spanId)) return query;
  const expand = query.expand.includes(spanId)
    ? query.expand.filter((id) => id !== spanId)
    : [...query.expand, spanId].slice(-MAX_ANALYSIS_IDS);
  return { ...query, expand };
}

export function focusNode(query: AnalysisQuery, nodeId: string | null): AnalysisQuery {
  return { ...query, selected: nodeId && SAFE_ID.test(nodeId) ? nodeId : null };
}
