import { codeEntitySchema, type CodeEntity, type SourceRange } from '@fluid-coding/contracts';

export type EditorLanguage = 'typescript' | 'javascript' | 'java' | 'pharo';

export function languageFromPath(path: string): EditorLanguage | null {
  if (/\.tsx?$/i.test(path)) return 'typescript';
  if (/\.jsx?$/i.test(path)) return 'javascript';
  if (/\.java$/i.test(path)) return 'java';
  if (/\.st$/i.test(path)) return 'pharo';
  return null;
}

/** Monaco has no Pharo grammar: the static provider still classifies the file. */
export function monacoLanguageFromPath(path: string): string {
  const language = languageFromPath(path);
  return language === 'pharo' ? 'plaintext' : (language ?? 'plaintext');
}

function positionAt(source: string, index: number): { line: number; column: number } {
  const before = source.slice(0, index).split('\n');
  const last = before[before.length - 1] ?? '';
  return { line: before.length - 1, column: last.length };
}

interface DeclarationRule {
  pattern: RegExp;
  kind: CodeEntity['kind'];
  nameGroup: number;
}

const declarationRules: Record<EditorLanguage, DeclarationRule[]> = {
  typescript: [
    { pattern: /\b(class|interface|function|const|let|var)\s+([A-Za-z_$][\w$]*)/g, kind: 'class', nameGroup: 2 },
    { pattern: /^\s{2,}([A-Za-z_$][\w$]*)\s*\([^)]*\)\s*[:{]/gm, kind: 'method', nameGroup: 1 },
  ],
  javascript: [
    { pattern: /\b(class|function|const|let|var)\s+([A-Za-z_$][\w$]*)/g, kind: 'class', nameGroup: 2 },
    { pattern: /^\s{2,}([A-Za-z_$][\w$]*)\s*\([^)]*\)\s*\{/gm, kind: 'method', nameGroup: 1 },
  ],
  java: [
    { pattern: /\b(class|interface|enum)\s+([A-Za-z_$][\w$]*)/g, kind: 'class', nameGroup: 2 },
    { pattern: /\b(?:public|private|protected|static|final)\s+(?:[\w$<>\[\]]+\s+)*([A-Za-z_$][\w$]*)\s*\(/g, kind: 'method', nameGroup: 1 },
  ],
  pharo: [
    { pattern: /^([A-Za-z_][\w]*)\s*>>\s*([A-Za-z_][\w]*)/gm, kind: 'method', nameGroup: 2 },
  ],
};

/** A tiny, deterministic declaration index: enough to power hover and go-to-definition. */
export function symbolsFromSource(path: string, source: string): CodeEntity[] {
  const language = languageFromPath(path);
  if (!language) return [];
  const found = new Map<string, CodeEntity>();
  declarationRules[language].forEach((rule) => {
    for (const match of source.matchAll(rule.pattern)) {
      const name = match[rule.nameGroup];
      const index = match.index;
      if (!name || index === undefined || found.has(name)) continue;
      const { line, column } = positionAt(source, index);
      const range: SourceRange = {
        startLine: line,
        startColumn: column,
        endLine: line,
        endColumn: column + name.length,
      };
      const entity = codeEntitySchema.parse({
        key: `${path}#${name}`,
        kind: rule.kind,
        name,
        language,
        file: path,
        range,
        external: false,
      });
      found.set(name, entity);
    }
  });
  return [...found.values()];
}

export function findSymbol(symbols: CodeEntity[], word: string): CodeEntity | undefined {
  return (
    symbols.find((symbol) => symbol.name === word) ??
    symbols.find((symbol) => symbol.name.toLowerCase() === word.toLowerCase())
  );
}

export function hoverText(symbol: CodeEntity): string {
  const line = (symbol.range?.startLine ?? 0) + 1;
  return [`**${symbol.kind}** \`${symbol.name}\``, `${symbol.file ?? 'buffer'}:${line}`].join('\n\n');
}

export function vscodeUrl(root: string, path: string): string {
  const prefix = root.startsWith('/') ? '' : '/';
  return `vscode://file${prefix}${root.replace(/\/$/, '')}/${path.replace(/^\//, '')}`;
}

export function fileName(path: string): string {
  const parts = path.split('/');
  return parts[parts.length - 1] ?? path;
}
