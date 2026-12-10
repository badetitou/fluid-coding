#!/usr/bin/env node
// FAF gate: initial JS must stay under 220 KB gzip (ADR-0082).
// Usage: node scripts/check-bundle.mjs [dist-dir]
// The optional dist dir exists so the check can be exercised without a web build.

import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { gzipSync } from 'node:zlib';

const ROOT = resolve(import.meta.dirname, '..');
const DIST = process.argv[2] ? resolve(process.argv[2]) : join(ROOT, 'apps', 'web', 'dist');
const BUDGET_BYTES = 220 * 1024;

function fail(message) {
  console.error(`check:bundle: ${message}`);
  process.exit(2);
}

if (!existsSync(DIST)) {
  fail(`${relative(ROOT, DIST)} not found; run pnpm build first.`);
}

const indexPath = join(DIST, 'index.html');
if (!existsSync(indexPath)) {
  fail(`${relative(ROOT, indexPath)} not found; run pnpm build first.`);
}

function listJsFiles(dir) {
  const files = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...listJsFiles(path));
    } else if (entry.isFile() && /\.m?js$/.test(entry.name)) {
      files.push(path);
    }
  }
  return files.sort();
}

function distPathFor(url) {
  const pathname = new URL(url, 'http://localhost/').pathname;
  return resolve(DIST, `.${decodeURIComponent(pathname)}`);
}

// Initial JS is what index.html loads eagerly: module scripts and modulepreload
// links. Route-level chunks stay lazy and do not count against the entry budget.
const html = readFileSync(indexPath, 'utf8');
const initialFiles = new Set();
for (const match of html.matchAll(/<(script|link)\b[^>]*>/gi)) {
  const tag = match[0];
  const url = tag.match(/\b(?:src|href)="([^"]+)"/i)?.[1];
  if (!url) continue;
  const rel = tag.match(/\brel="([^"]*)"/i)?.[1] ?? '';
  const eager = match[1].toLowerCase() === 'script' || rel.split(/\s+/).includes('modulepreload');
  const file = distPathFor(url);
  if (eager && /\.m?js$/.test(file)) {
    initialFiles.add(file);
  }
}

for (const file of initialFiles) {
  if (!existsSync(file)) {
    fail(`index.html references ${relative(DIST, file)}, which does not exist.`);
  }
}

const files = listJsFiles(DIST);
if (files.length === 0) {
  fail(`no JS assets found in ${relative(ROOT, DIST)}.`);
}

const rows = files.map((file) => {
  const raw = statSync(file).size;
  const gzip = gzipSync(readFileSync(file), { level: 9 }).length;
  return { path: relative(DIST, file), raw, gzip, initial: initialFiles.has(file) };
});

if (initialFiles.size === 0) {
  console.warn('check:bundle: no eager script in index.html; measuring every JS asset.');
  for (const row of rows) row.initial = true;
}

const kib = (bytes) => `${(bytes / 1024).toFixed(1)} KiB`;
const width = Math.max(5, ...rows.map((row) => row.path.length));
console.log(`${'asset'.padEnd(width)}  ${'raw'.padStart(10)}  ${'gzip'.padStart(10)}  initial`);
console.log(`${'-'.repeat(width)}  ${'-'.repeat(10)}  ${'-'.repeat(10)}  -------`);
for (const row of rows) {
  console.log(
    `${row.path.padEnd(width)}  ${kib(row.raw).padStart(10)}  ${kib(row.gzip).padStart(10)}  ${
      row.initial ? 'yes' : 'no'
    }`,
  );
}

const sum = (list, key) => list.reduce((total, row) => total + row[key], 0);
const initialRows = rows.filter((row) => row.initial);
const initialGzip = sum(initialRows, 'gzip');

console.log('');
console.log(`initial JS: ${kib(initialGzip)} gzip across ${initialRows.length} asset(s)`);
console.log(`all JS:     ${kib(sum(rows, 'gzip'))} gzip across ${rows.length} asset(s)`);
console.log(`budget:     ${kib(BUDGET_BYTES)} gzip`);

if (initialGzip > BUDGET_BYTES) {
  console.error(`check:bundle: FAIL, initial JS is ${kib(initialGzip - BUDGET_BYTES)} over budget.`);
  process.exit(1);
}

console.log('check:bundle: OK');
