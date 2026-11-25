export type TokenKind =
  | 'plain'
  | 'keyword'
  | 'string'
  | 'comment'
  | 'number'
  | 'type'
  | 'fn'
  | 'punct';

export interface Token {
  kind: TokenKind;
  text: string;
}

const KEYWORDS = new Set([
  'import',
  'from',
  'export',
  'function',
  'class',
  'interface',
  'type',
  'const',
  'let',
  'var',
  'return',
  'if',
  'else',
  'throw',
  'new',
  'this',
  'as',
  'of',
  'in',
  'for',
  'while',
  'extends',
  'implements',
  'true',
  'false',
  'null',
  'undefined',
  'async',
  'await',
  'public',
  'private',
  'readonly',
  'void',
  'string',
  'number',
  'boolean',
]);

const IDENT_START = /[A-Za-z_$]/;
const IDENT_PART = /[A-Za-z0-9_$]/;
const DIGIT = /[0-9]/;
const SPACE = /\s/;

/** A deliberately small tokenizer: enough tint for a read-only viewer, no parser. */
export function tokenizeLine(line: string): Token[] {
  const tokens: Token[] = [];
  const push = (kind: TokenKind, text: string) => {
    if (text.length > 0) tokens.push({ kind, text });
  };

  const trimmed = line.trimStart();
  if (
    trimmed.startsWith('//') ||
    trimmed.startsWith('/*') ||
    trimmed.startsWith('*/') ||
    trimmed.startsWith('*')
  ) {
    return line.length > 0 ? [{ kind: 'comment', text: line }] : [];
  }

  let i = 0;
  while (i < line.length) {
    const ch = line.charAt(i);

    if (ch === '/' && line.charAt(i + 1) === '/') {
      push('comment', line.slice(i));
      break;
    }

    if (ch === '"' || ch === "'" || ch === '`') {
      let j = i + 1;
      while (j < line.length) {
        const current = line.charAt(j);
        if (current === '\\') {
          j += 2;
          continue;
        }
        j += 1;
        if (current === ch) break;
      }
      push('string', line.slice(i, j));
      i = j;
      continue;
    }

    if (SPACE.test(ch)) {
      let j = i + 1;
      while (j < line.length && SPACE.test(line.charAt(j))) j += 1;
      push('plain', line.slice(i, j));
      i = j;
      continue;
    }

    if (IDENT_START.test(ch)) {
      let j = i + 1;
      while (j < line.length && IDENT_PART.test(line.charAt(j))) j += 1;
      const word = line.slice(i, j);
      let k = j;
      while (k < line.length && line.charAt(k) === ' ') k += 1;
      const followedByParen = line.charAt(k) === '(';
      const kind: TokenKind = KEYWORDS.has(word)
        ? 'keyword'
        : followedByParen
          ? 'fn'
          : /^[A-Z]/.test(word)
            ? 'type'
            : 'plain';
      push(kind, word);
      i = j;
      continue;
    }

    if (DIGIT.test(ch)) {
      let j = i + 1;
      while (j < line.length && /[0-9._]/.test(line.charAt(j))) j += 1;
      push('number', line.slice(i, j));
      i = j;
      continue;
    }

    push('punct', ch);
    i += 1;
  }

  return tokens;
}
