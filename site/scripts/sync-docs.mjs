import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptsDir = path.dirname(fileURLToPath(import.meta.url));
const docsDir = path.resolve(scriptsDir, '../../docs');
const outDir = path.resolve(scriptsDir, '../src/content/docs');
const astroConfig = readFileSync(path.resolve(scriptsDir, '../astro.config.mjs'), 'utf8');
const baseMatch = astroConfig.match(/base:\s*['"]([^'"]+)['"]/);
const siteBase = `${(baseMatch?.[1] ?? '').replace(/\/+$/, '')}/`;

function listMarkdown(dir, prefix = '') {
  return readdirSync(dir, { withFileTypes: true })
    .flatMap((entry) => {
      const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
      if (entry.isDirectory()) return listMarkdown(path.join(dir, entry.name), rel);
      return entry.isFile() && entry.name.endsWith('.md') ? [rel] : [];
    })
    .sort();
}

const files = listMarkdown(docsDir);
const known = new Set(files);

// A doc's source path becomes its site route: decisions/README.md -> decisions.
function routeOf(rel) {
  const withoutExt = rel.replace(/\.md$/i, '');
  return withoutExt === 'README' || withoutExt.endsWith('/README')
    ? withoutExt.slice(0, -'README'.length)
    : withoutExt;
}

function rewriteTarget(dest, currentRel) {
  const trimmed = dest.trim();
  // Leave absolute, external, anchor-only and non-Markdown links untouched.
  if (!trimmed || /^(?:[a-z][a-z0-9+.-]*:|\/\/|\/|#)/i.test(trimmed)) return null;
  const [hrefPath, ...fragment] = trimmed.split('#');
  let decoded = hrefPath;
  try {
    decoded = decodeURIComponent(hrefPath);
  } catch {
    // Keep the original if it is not valid percent-encoding.
  }
  if (!decoded.toLowerCase().endsWith('.md')) return null;

  let target = path.posix.normalize(path.posix.join(path.posix.dirname(currentRel), decoded));
  if (!known.has(target)) {
    // architecture.md contains a historic ./docs/... link; tolerate it.
    const withoutDuplicateRoot = target.replace(/^(?:docs\/)+/, '');
    if (known.has(withoutDuplicateRoot)) target = withoutDuplicateRoot;
  }
  if (!known.has(target)) return null;

  // Docs are served from /docs/<route>/. Use base-prefixed absolute URLs so every
  // internal href keeps the GitHub Pages base, whatever page it appears on.
  const route = routeOf(target).replace(/\/+$/, '');
  const href = `${siteBase}docs${route ? `/${route}` : ''}/`;
  return fragment.length ? `${href}#${fragment.join('#')}` : href;
}

// The public site stays product-facing. The private docs remain the source of truth;
// only their generated site copies are reworded here.
function forSite(text) {
  return text
    .replace(/\*\*Fast as Fuck\*\*/g, '**Fast and responsive**')
    .replace(/# Performance budgets — FAF/g, '# Performance budgets')
    .replace(/\bstays FAF\b/g, 'stays fast')
    .replace(/\bFAF is a release gate\b/g, 'Performance is a release gate')
    .replace(/\bFAF budgets\b/g, 'performance budgets')
    .replace(/\bFAF\b/g, 'performance')
    .replace(/^(#{1,6}\s+)performance/gm, '$1Performance');
}

function codeSpans(line) {
  const spans = [];
  let cursor = 0;
  while (cursor < line.length) {
    const start = line.indexOf('`', cursor);
    if (start === -1) break;
    let ticks = 1;
    while (line[start + ticks] === '`') ticks += 1;
    const marker = '`'.repeat(ticks);
    const end = line.indexOf(marker, start + ticks);
    if (end === -1) {
      spans.push([start, line.length]);
      break;
    }
    spans.push([start, end + ticks]);
    cursor = end + ticks;
  }
  return spans;
}

function rewriteBody(body, currentRel) {
  let fenced = false;
  return body
    .split('\n')
    .map((line) => {
      if (/^\s*(```|~~~)/.test(line)) {
        fenced = !fenced;
        return line;
      }
      if (fenced) return line;
      const spans = codeSpans(line);
      return line.replace(/\[([^\]\n]*)\]\(([^)\n]+)\)/g, (match, label, dest, offset) => {
        if (spans.some(([start, end]) => offset >= start && offset < end)) return match;
        const rewritten = rewriteTarget(dest, currentRel);
        return rewritten ? `[${label}](${rewritten})` : match;
      });
    })
    .join('\n');
}

function frontmatterFor(rel, body) {
  const lines = body.split('\n');
  const titleIndex = lines.findIndex((line) => /^#\s+/.test(line));
  const fallbackTitle = rel.replace(/\.md$/i, '').replace(/\/README$/, '');
  const title = titleIndex === -1 ? fallbackTitle : lines[titleIndex].replace(/^#\s+/, '').trim();
  const descriptionLine = lines.slice(titleIndex + 1).find((line) => {
    const trimmed = line.trim();
    return trimmed && !/^(?:#|>|```|~~~|\||---)/.test(trimmed);
  });
  const description = descriptionLine
    ? descriptionLine
        .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
        .replace(/[*_`]/g, '')
        .trim()
        .slice(0, 180)
    : `${title} — documentation for fluid-coding.`;
  return `---\ntitle: ${JSON.stringify(title)}\ndescription: ${JSON.stringify(description)}\n---\n\n`;
}

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });

for (const rel of files) {
  const source = forSite(readFileSync(path.join(docsDir, rel), 'utf8').replace(/\r\n/g, '\n'));
  const existing = source.match(/^---\n[\s\S]*?\n---\n/);
  const frontmatter = existing ? `${existing[0]}\n` : frontmatterFor(rel, source);
  const body = rewriteBody(existing ? source.slice(existing[0].length) : source, rel);
  const destination = path.join(outDir, rel);
  mkdirSync(path.dirname(destination), { recursive: true });
  writeFileSync(destination, frontmatter + body, 'utf8');
}

console.log(`synced ${files.length} markdown docs into ${path.relative(process.cwd(), outDir)}`);
