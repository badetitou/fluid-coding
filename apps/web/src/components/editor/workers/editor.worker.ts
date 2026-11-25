// Local worker entry so Vite can bundle Monaco without a CDN.
// `monaco-editor` maps bare subpaths into `esm/vs` via its exports map.
import 'monaco-editor/editor/editor.worker.js';
