import { useEffect, useRef } from 'react';
import Editor, { type BeforeMount, type Monaco } from '@monaco-editor/react';
import type * as MonacoApi from 'monaco-editor';
import { findSymbol, hoverText, languageFromPath, symbolsFromSource } from '../../lib/editor';
import { monacoTheme } from './setup';

export interface MonacoEditorProps {
  path: string;
  value: string;
  language: string;
  onChange(value: string): void;
}

interface Disposable {
  dispose(): void;
}

const providerLanguages = ['typescript', 'javascript', 'java', 'plaintext'];

/** Monaco models use URI paths; recover the workspace path for the static index. */
function modelPath(model: MonacoApi.editor.ITextModel): string {
  return model.uri.path.replace(/^\//, '');
}

function locationRange(startLine: number, startColumn: number, endColumn: number) {
  return {
    startLineNumber: startLine + 1,
    startColumn: startColumn + 1,
    endLineNumber: startLine + 1,
    endColumn: endColumn + 1,
  };
}

function symbolAt(model: MonacoApi.editor.ITextModel, position: MonacoApi.IPosition) {
  const word = model.getWordAtPosition(position)?.word;
  if (!word) return null;
  const path = modelPath(model);
  if (!languageFromPath(path)) return null;
  return findSymbol(symbolsFromSource(path, model.getValue()), word);
}

/** Lazily imported module: Monaco and its workers only exist in this chunk. */
export function MonacoEditor({ path, value, language, onChange }: MonacoEditorProps) {
  const disposables = useRef<Disposable[]>([]);

  useEffect(
    () => () => {
      disposables.current.forEach((item) => item.dispose());
      disposables.current = [];
    },
    [],
  );

  const beforeMount: BeforeMount = (api: Monaco) => {
    disposables.current.forEach((item) => item.dispose());
    disposables.current = providerLanguages.flatMap((id) => [
      api.languages.registerHoverProvider(id, {
        provideHover(model: MonacoApi.editor.ITextModel, position: MonacoApi.IPosition) {
          const symbol = symbolAt(model, position);
          const range = symbol?.range;
          if (!symbol || !range) return null;
          return { contents: [{ value: hoverText(symbol) }] };
        },
      }),
      api.languages.registerDefinitionProvider(id, {
        provideDefinition(model: MonacoApi.editor.ITextModel, position: MonacoApi.IPosition) {
          const symbol = symbolAt(model, position);
          const range = symbol?.range;
          if (!range) return null;
          return [
            {
              uri: model.uri,
              range: locationRange(range.startLine, range.startColumn, range.endColumn),
            },
          ];
        },
      }),
    ]);
  };

  return (
    <Editor
      path={path}
      language={language}
      value={value}
      theme={monacoTheme}
      beforeMount={beforeMount}
      onChange={(next) => onChange(next ?? '')}
      loading={<div className="editor-loading">Starting local Monaco…</div>}
      options={{
        automaticLayout: true,
        fontSize: 13,
        lineHeight: 21,
        minimap: { enabled: false },
        readOnly: false,
        scrollBeyondLastLine: false,
        tabSize: 2,
      }}
    />
  );
}
