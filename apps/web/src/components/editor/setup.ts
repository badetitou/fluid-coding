import { loader } from '@monaco-editor/react';
import * as monaco from 'monaco-editor';
import EditorWorker from './workers/editor.worker?worker';
import TypeScriptWorker from './workers/ts.worker?worker';

interface MonacoEnvironment {
  getWorker(workerId: string, label: string): Worker;
}

type MonacoHost = typeof globalThis & { MonacoEnvironment?: MonacoEnvironment };

export const monacoTheme = 'fluid-night';

/** Use bundled workers and a bundled Monaco instance; no CDN or runtime download. */
export function setupMonaco(): void {
  const host = self as unknown as MonacoHost;
  host.MonacoEnvironment = {
    getWorker(_workerId: string, label: string): Worker {
      return label === 'typescript' || label === 'javascript'
        ? new TypeScriptWorker()
        : new EditorWorker();
    },
  };
  monaco.editor.defineTheme(monacoTheme, {
    base: 'vs-dark',
    inherit: true,
    rules: [
      { token: 'comment', foreground: '7D90A8', fontStyle: 'italic' },
      { token: 'keyword', foreground: 'A78BFA' },
      { token: 'string', foreground: 'F0B782' },
      { token: 'type', foreground: '7DD3FC' },
      { token: 'identifier', foreground: 'E7EEF8' },
    ],
    colors: {
      'editor.background': '#0B1420',
      'editor.foreground': '#E7EEF8',
      'editorLineNumber.foreground': '#4C617B',
      'editorLineNumber.activeForeground': '#2DD4BF',
      'editor.lineHighlightBackground': '#101D2B',
      'editor.selectionBackground': '#1C4C52',
      'editorCursor.foreground': '#2DD4BF',
    },
  });
  loader.config({ monaco });
}

setupMonaco();
