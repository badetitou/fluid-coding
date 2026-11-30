/** Pure Markdown reading for chat messages. It builds a small tree that React renders as elements,
 *  so no HTML string is ever injected: raw HTML in a message stays visible text.
 *  Covered: headings, paragraphs, bullet and numbered lists, fenced code, `inline code`, **bold**,
 *  *italic*, __bold__, and links (http, https and mailto only). Anything else reads as plain text. */

export type Inline =
  | { kind: 'text'; text: string }
  | { kind: 'break' }
  | { kind: 'code'; text: string }
  | { kind: 'strong'; children: Inline[] }
  | { kind: 'em'; children: Inline[] }
  | { kind: 'link'; href: string; children: Inline[] };

export type Block =
  | { kind: 'heading'; level: number; children: Inline[] }
  | { kind: 'paragraph'; children: Inline[] }
  | { kind: 'list'; ordered: boolean; start: number; items: Inline[][] }
  | { kind: 'code'; text: string };

const FENCE_OPEN = /^ {0,3}(`{3,}|~{3,})/;
const HEADING = /^ {0,3}(#{1,6})(?:\s+(.*?))?\s*$/;
const BULLET = /^ {0,3}[-*+]\s+(.*)$/;
const ORDERED = /^ {0,3}(\d{1,9})[.)]\s+(.*)$/;

/** Parses a message into blocks. An unclosed fence runs to the end, so a streaming reply reads well. */
export function parseBlocks(source: string): Block[] {
  const lines = source.replace(/\r\n?/g, '\n').split('\n');
  const blocks: Block[] = [];
  let paragraph: string[] = [];
  let index = 0;

  const flush = () => {
    if (paragraph.length > 0) blocks.push({ kind: 'paragraph', children: parseInline(paragraph.join('\n')) });
    paragraph = [];
  };

  while (index < lines.length) {
    const line = lines[index] ?? '';
    const fence = FENCE_OPEN.exec(line);
    if (fence) {
      flush();
      const marker = fence[1] ?? '```';
      const body: string[] = [];
      index += 1;
      while (index < lines.length && !isFenceClose(lines[index] ?? '', marker)) {
        body.push(lines[index] ?? '');
        index += 1;
      }
      blocks.push({ kind: 'code', text: body.join('\n') });
      index += 1;
      continue;
    }
    const heading = HEADING.exec(line);
    if (heading) {
      flush();
      const text = (heading[2] ?? '').replace(/\s+#+$/, '').replace(/^#+$/, '');
      blocks.push({ kind: 'heading', level: heading[1]?.length ?? 1, children: parseInline(text) });
      index += 1;
      continue;
    }
    if (BULLET.test(line) || ORDERED.test(line)) {
      flush();
      index = readList(lines, index, blocks);
      continue;
    }
    if (line.trim() === '') {
      flush();
    } else {
      paragraph.push(line.trim());
    }
    index += 1;
  }
  flush();
  return blocks;
}

/** A closing fence repeats the opening character at least as many times as the opening run. */
function isFenceClose(line: string, marker: string): boolean {
  const trimmed = line.trim();
  return trimmed.length >= marker.length && [...trimmed].every((char) => char === marker[0]);
}

function isWordBefore(text: string, index: number): boolean {
  return index > 0 && /\w/.test(text[index - 1] ?? '');
}

/** Reads one list starting at `start`: items of the same kind, plus indented continuation lines. */
function readList(lines: string[], start: number, blocks: Block[]): number {
  const ordered = ORDERED.test(lines[start] ?? '');
  const first = ordered ? ORDERED.exec(lines[start] ?? '') : null;
  const startNumber = first ? Number(first[1]) : 1;
  const items: string[][] = [];
  let index = start;
  while (index < lines.length) {
    const line = lines[index] ?? '';
    const item = ordered ? ORDERED.exec(line) : BULLET.exec(line);
    if (item) {
      items.push([ordered ? (item[2] ?? '') : (item[1] ?? '')]);
    } else if (items.length > 0 && line.trim() !== '' && /^ {2,}\S/.test(line)) {
      items[items.length - 1]?.push(line.trim());
    } else {
      break;
    }
    index += 1;
  }
  blocks.push({
    kind: 'list',
    ordered,
    start: startNumber,
    items: items.map((parts) => parseInline(parts.join('\n'))),
  });
  return index;
}

const LINK = /\[([^\]\n]+)\]\(([^()\s]+)(?:\s+"[^"\n]*")?\)/y;
const STRONG = /(\*\*|__)(?=\S)([\s\S]*?\S)\1/y;
const EM = /\*(?=\S)([^*\n]*\S)\*/y;
const BARE_URL = /https?:\/\/[^\s<>()[\]]*[^\s<>()[\].,;:!?'"]/y;

/** Parses inline text. Unmatched markers stay literal characters. */
export function parseInline(text: string): Inline[] {
  const out: Inline[] = [];
  let buffer = '';
  const pushText = (value: string) => {
    buffer += value;
  };
  const flushText = () => {
    if (buffer !== '') out.push({ kind: 'text', text: buffer });
    buffer = '';
  };

  let i = 0;
  while (i < text.length) {
    const char = text[i] ?? '';
    if (char === '\n') {
      flushText();
      out.push({ kind: 'break' });
      i += 1;
      continue;
    }
    if (char === '`') {
      const run = /^`+/.exec(text.slice(i))?.[0] ?? '`';
      const close = text.indexOf(run, i + run.length);
      const after = close >= 0 ? text[close + run.length] : undefined;
      if (close > i + run.length && after !== '`') {
        flushText();
        out.push({ kind: 'code', text: text.slice(i + run.length, close).replace(/^ (.*) $/, '$1') });
        i = close + run.length;
        continue;
      }
      pushText(run);
      i += run.length;
      continue;
    }
    if (char === '[') {
      LINK.lastIndex = i;
      const match = LINK.exec(text);
      if (match) {
        flushText();
        const href = safeHref(match[2] ?? '');
        const children = parseInline(match[1] ?? '');
        // An unsafe target keeps its label as plain text and drops the link.
        if (href) out.push({ kind: 'link', href, children });
        else out.push(...children);
        i += match[0].length;
        continue;
      }
    }
    if (char === '*' || (char === '_' && !isWordBefore(text, i))) {
      STRONG.lastIndex = i;
      const strong = STRONG.exec(text);
      if (strong) {
        flushText();
        out.push({ kind: 'strong', children: parseInline(strong[2] ?? '') });
        i += strong[0].length;
        continue;
      }
    }
    if (char === '*') {
      EM.lastIndex = i;
      const em = EM.exec(text);
      if (em) {
        flushText();
        out.push({ kind: 'em', children: parseInline(em[1] ?? '') });
        i += em[0].length;
        continue;
      }
    }
    if (char === 'h' && !isWordBefore(text, i)) {
      BARE_URL.lastIndex = i;
      const url = BARE_URL.exec(text);
      const href = url ? safeHref(url[0]) : null;
      if (url && href) {
        flushText();
        out.push({ kind: 'link', href, children: [{ kind: 'text', text: url[0] }] });
        i += url[0].length;
        continue;
      }
    }
    pushText(char);
    i += 1;
  }
  flushText();
  return out;
}

/** Only web and mail links become anchors; anything else (javascript:, data:, relative paths) is text. */
export function safeHref(url: string): string | null {
  try {
    const parsed = new URL(url);
    return ['http:', 'https:', 'mailto:'].includes(parsed.protocol) ? parsed.href : null;
  } catch {
    return null;
  }
}
