import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { pluginAnnotationsSchema, pluginFindingsSchema, pluginGroupsSchema } from './index';

// Shared with the Rust test in `fluid-core` (`plugins/result_shapes_tests.rs`).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const views = JSON.parse(readFileSync(resolve(fixtureDir, 'plugin-result-views.json'), 'utf8')) as {
  cases: { name: string; shape: string; data: unknown }[];
};

const schemas = {
  groups: pluginGroupsSchema,
  annotations: pluginAnnotationsSchema,
  findings: pluginFindingsSchema,
};

describe('review display shapes', () => {
  it('accept exactly the cases the fixture marks with their shape', () => {
    for (const { name, shape, data } of views.cases) {
      for (const [view, schema] of Object.entries(schemas)) {
        expect(schema.safeParse(data).success, `${name} as ${view}`).toBe(shape === view);
      }
    }
  });

  it('refuses a fixture case for the reason its name gives', () => {
    const issues = (name: string, schema: { safeParse: (data: unknown) => { error?: { issues: { message: string }[] } } }) =>
      schema.safeParse(views.cases.find((item) => item.name === name)?.data).error?.issues.map((issue) => issue.message) ?? [];
    expect(issues('annotations with a fold that ends before it starts', pluginAnnotationsSchema)).toContain('noise:login.tsx:10: a fold needs endLine >= line');
    expect(issues('annotations with an approximate exact chip', pluginAnnotationsSchema).join()).toMatch(/approximate forbids exact/);
    expect(issues('annotations with shown over total', pluginAnnotationsSchema).join()).toMatch(/shown/);
    expect(issues('groups whose entity progress does not add up', pluginGroupsSchema).join()).toMatch(/sum to total/);
    expect(issues('groups whose layers do not sum to the top level', pluginGroupsSchema).join()).toMatch(/do not add up/);
  });

  it('keep the delete-only files and the unplaced count of Change Shape', () => {
    const sample = views.cases.find((item) => item.name === 'groups from change shape with delete-only files')?.data;
    expect(pluginGroupsSchema.parse(sample)).toMatchObject({ deletedFiles: ['src/old/store.ts'], deletedShown: 1, deletedTotal: 1, unplacedFiles: 1 });
    expect(pluginGroupsSchema.safeParse({ ...(sample as object), deletedShown: 5 }).success).toBe(false);
  });

  it('accept the answer of the blast-radius analysis, a Rust-checked fixture, with its limits', () => {
    const sample = views.cases.find((item) => item.name === 'annotations from blast radius')?.data;
    const parsed = pluginAnnotationsSchema.parse(sample);
    expect(parsed.annotations[0]).toMatchObject({ approximate: true, kind: 'chip', source: 'blast-radius' });
    expect(parsed.annotations[0]?.label.length).toBeLessThanOrEqual(80);
    expect(parsed.annotations[0]?.detail?.length).toBeLessThanOrEqual(500);
  });

  it('keep an empty list with the scope it searched', () => {
    const none = views.cases.find((item) => item.name === 'annotations none found')?.data;
    expect(pluginAnnotationsSchema.parse(none)).toMatchObject({ annotations: [], shown: 0, total: 0 });
  });

  it('require progress to be present at every level or none', () => {
    const base = views.cases.find((item) => item.name === 'groups with progress')?.data as Record<string, unknown>;
    const { progress: _progress, ...withoutTop } = base;
    expect(pluginGroupsSchema.safeParse(withoutTop).success).toBe(false);
  });

  it('accept a truncated list when it says how many there were', () => {
    const base = views.cases.find((item) => item.name === 'findings with one verified finding')?.data as { total: number };
    expect(base.total).toBeGreaterThan(1);
    expect(pluginFindingsSchema.safeParse(base).success).toBe(true);
  });
});
