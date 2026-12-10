import type cytoscape from 'cytoscape';

/** The theme tokens Cytoscape needs as concrete values: it draws on a canvas, so CSS variables do not reach it. */
export function readTokens(root: HTMLElement = document.documentElement): Record<string, string> {
  const computed = getComputedStyle(root);
  const read = (name: string) => computed.getPropertyValue(name).trim();
  return {
    ink: read('--ink'),
    ink2: read('--ink-2'),
    ink3: read('--ink-3'),
    line: read('--line'),
    panel: read('--panel'),
    panel2: read('--panel-2'),
    bg2: read('--bg-2'),
    teal: read('--teal'),
    green: read('--green'),
    sans: read('--font-ui') || 'system-ui, sans-serif',
    code: read('--font-code') || 'ui-monospace, monospace',
    scheme: computed.colorScheme.includes('light') ? 'light' : 'dark',
  };
}

/** The Cytoscape stylesheet of the map. Sizes come from the data (`w`, `h`), set by the layout. */
export function mapStylesheet(t: Record<string, string>): cytoscape.StylesheetJson {
  return [
    {
      selector: 'node',
      style: {
        shape: 'round-rectangle',
        'background-color': t.panel2,
        'border-width': 1.5,
        'border-color': t.ink3,
        label: 'data(label)',
        color: t.ink,
        'font-size': 12,
        'font-family': t.sans,
        'text-valign': 'center',
        'text-halign': 'center',
        'text-wrap': 'wrap',
        'overlay-opacity': 0,
      },
    },
    { selector: 'node.leaf, node.exp', style: { width: 'data(w)', height: 'data(h)' } },
    { selector: 'node.leaf', style: { 'font-family': t.code, 'font-size': 11 } },
    {
      selector: 'node.exp',
      style: { 'border-style': 'dashed', 'border-color': t.ink2, 'border-width': 2 },
    },
    {
      selector: ':parent',
      style: {
        'background-color': t.panel,
        'background-opacity': 0.85,
        'text-valign': 'top',
        'text-halign': 'center',
        'text-margin-y': -2,
        padding: '16px',
        'compound-sizing-wrt-labels': 'include',
        'font-weight': 600,
        'border-color': t.line,
      },
    },
    { selector: 'node.tagn', style: { 'border-color': 'data(color)', 'border-width': 3, 'font-weight': 600 } },
    { selector: 'node.chg', style: { 'border-color': t.green, 'border-width': 4 } },
    { selector: 'node.chg.leaf', style: { 'border-style': 'double', 'border-width': 6 } },
    { selector: 'node:selected', style: { 'border-color': t.teal } },
    {
      selector: 'edge',
      style: {
        events: 'no',
        'curve-style': 'bezier',
        width: 'data(lw)',
        'line-color': t.ink3,
        'target-arrow-color': t.ink3,
        'target-arrow-shape': 'triangle',
        'arrow-scale': 1.1,
        opacity: 0.6,
        label: 'data(weight)',
        'font-size': 9,
        color: t.ink2,
        'text-background-color': t.bg2,
        'text-background-opacity': 1,
        'text-background-padding': '2px',
        'font-family': t.sans,
      },
    },
    { selector: 'edge.behind', style: { opacity: 0.15, label: '' } },
    {
      selector: 'edge.hl',
      style: { 'line-color': t.teal, 'target-arrow-color': t.teal, opacity: 1, 'z-index': 9, label: 'data(weight)' },
    },
  ];
}
