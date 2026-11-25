import { describe, expect, it } from 'vitest';
import {
  fileName,
  findSymbol,
  hoverText,
  languageFromPath,
  monacoLanguageFromPath,
  symbolsFromSource,
  vscodeUrl,
} from './editor';

const typeScriptSource = [
  'export function applyTag(input: unknown) {',
  '  const tag = String(input);',
  '  return tag;',
  '}',
].join('\n');

describe('languageFromPath', () => {
  it('classifies editor files from their extension', () => {
    expect(languageFromPath('src/a.ts')).toBe('typescript');
    expect(languageFromPath('src/a.tsx')).toBe('typescript');
    expect(languageFromPath('src/a.js')).toBe('javascript');
    expect(languageFromPath('src/A.java')).toBe('java');
    expect(languageFromPath('src/A.class.st')).toBe('pharo');
    expect(languageFromPath('README.md')).toBeNull();
  });

  it('maps Pharo to a Monaco-supported editor language', () => {
    expect(monacoLanguageFromPath('src/A.class.st')).toBe('plaintext');
    expect(monacoLanguageFromPath('src/A.java')).toBe('java');
    expect(fileName('src/tags/applyTag.ts')).toBe('applyTag.ts');
  });
});

describe('symbolsFromSource', () => {
  it('builds a deterministic declaration index for hover and definition', () => {
    const symbols = symbolsFromSource('src/tags/applyTag.ts', typeScriptSource);
    const symbol = findSymbol(symbols, 'applyTag');
    expect(symbol?.name).toBe('applyTag');
    expect(symbol?.range?.startLine).toBe(0);
    expect(hoverText(symbol!)).toContain('applyTag');
    expect(hoverText(symbol!)).toContain('src/tags/applyTag.ts:1');
  });

  it('indexes Java methods, Pharo selectors and ignores unknown languages', () => {
    expect(
      symbolsFromSource('A.java', 'public class A { public int score() { return 1; } }').map(
        (symbol) => symbol.name,
      ),
    ).toContain('score');
    expect(symbolsFromSource('A.class.st', 'TagStore >> applyTag: aTag [ ^ aTag ]').map((symbol) => symbol.name)).toContain('applyTag');
    expect(symbolsFromSource('README.md', 'anything')).toEqual([]);
  });
});

describe('vscodeUrl', () => {
  it('builds a file escape-hatch URL without doubling slashes', () => {
    expect(vscodeUrl('/Users/me/repo', 'src/a.ts')).toBe('vscode://file/Users/me/repo/src/a.ts');
    expect(vscodeUrl('C:/repo', '/src/a.ts')).toBe('vscode://file/C:/repo/src/a.ts');
  });
});
