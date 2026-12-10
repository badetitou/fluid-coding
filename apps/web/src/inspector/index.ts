// The public face of the inspector. A view imports from here; the inspector imports no view.
export { InspectorHost } from './InspectorHost';
export { closeInspector, inspect, openEntityMenu } from './store';
export type { Anchor } from './store';
