import { copyFileSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptsDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptsDir, '../..');
const demoDir = path.join(repoRoot, 'demo');
const assetsDir = path.join(repoRoot, 'assets');
const outDir = path.resolve(scriptsDir, '../public/demo');

// The showcase uses screenshots only. Source reels stay in demo/ for later rework.
rmSync(outDir, { recursive: true, force: true });
mkdirSync(path.join(outDir, 'screenshots'), { recursive: true });

const screenshots = readdirSync(path.join(demoDir, 'screenshots'))
  .filter((name) => name.toLowerCase().endsWith('.png'))
  .sort();
for (const name of screenshots) {
  copyFileSync(path.join(demoDir, 'screenshots', name), path.join(outDir, 'screenshots', name));
}
copyFileSync(path.join(assetsDir, 'logo.svg'), path.join(outDir, 'logo.svg'));

console.log(
  `synced ${screenshots.length} screenshots and the logo into ${path.relative(process.cwd(), outDir)}`,
);
