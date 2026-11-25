import { describe, expect, it } from 'vitest';
import {
  languageProviderManifestsSchema,
  languageProviderSchema,
  languageQuery,
  languageQueryResultSchema,
  languageQuerySchema,
} from './language-provider';

const manifest = {
  id: 'typescript-static',
  label: 'TypeScript (static)',
  languages: ['typescript', 'tsx'],
  mode: 'static' as const,
  capabilities: { symbols: true, relations: true, impact: true, eval: true },
};

describe('languageProviderManifestsSchema', () => {
  it('parses provider manifests and defaults to an empty list', () => {
    const parsed = languageProviderManifestsSchema.parse([manifest]);
    expect(parsed[0]?.id).toBe('typescript-static');
    expect(languageProviderManifestsSchema.parse(undefined)).toEqual([]);
  });

  it('rejects a manifest without languages', () => {
    expect(
      languageProviderManifestsSchema.safeParse([{ ...manifest, languages: [] }]).success,
    ).toBe(false);
  });

  it('defaults static built-ins to the native server tier', () => {
    const parsed = languageProviderSchema.parse(manifest);
    expect(parsed.runtime).toBe('native');
    expect(parsed.host).toBe('server');
    expect(parsed.entry).toBe('');
    expect(parsed.permissions).toEqual([]);
    expect(parsed.slots).toEqual([]);
    expect(parsed.contractVersion).toBe(1);
  });

  it('accepts a web/wasm tier and rejects invalid delivery metadata', () => {
    const portable = languageProviderSchema.parse({
      ...manifest,
      runtime: 'wasm',
      host: 'both',
      entry: 'dist/analyzer.wasm',
      slots: ['code.relation.badge'],
      contractVersion: 1,
    });
    expect(portable.runtime).toBe('wasm');
    expect(portable.host).toBe('both');
    expect(languageProviderSchema.safeParse({ ...manifest, runtime: 'electron' }).success).toBe(
      false,
    );
    expect(
      languageProviderSchema.safeParse({
        ...manifest,
        permissions: ['process:spawn', 'process:spawn'],
      }).success,
    ).toBe(false);
  });
});

describe('languageQuery', () => {
  it('applies defaults and keeps the source text', () => {
    expect(languageQuery({ path: 'src/Foo.ts', source: 'class Foo {}' })).toEqual({
      path: 'src/Foo.ts',
      source: 'class Foo {}',
      language: undefined,
      symbols: true,
      relations: true,
    });
  });

  it('accepts a rust query', () => {
    expect(languageQuery({ path: 'src/lib.rs', source: 'pub fn main() {}', language: 'rust' })).toEqual({
      path: 'src/lib.rs',
      source: 'pub fn main() {}',
      language: 'rust',
      symbols: true,
      relations: true,
    });
  });

  it('rejects a query without a path or with an unknown language', () => {
    expect(languageQuerySchema.safeParse({ source: '' }).success).toBe(false);
    expect(
      languageQuerySchema.safeParse({ path: 'src/main.foo', source: '', language: 'foo' }).success,
    ).toBe(false);
  });
});

describe('languageQueryResultSchema', () => {
  it('defaults empty symbols and relations', () => {
    const result = languageQueryResultSchema.parse({ providerId: 'java-static' });
    expect(result).toEqual({ providerId: 'java-static', symbols: [], relations: [] });
  });

  it('validates graph facts returned by a provider', () => {
    const result = languageQueryResultSchema.parse({
      providerId: 'typescript-static',
      symbols: [{ key: 'src/Foo.ts#Foo', kind: 'class', name: 'Foo' }],
      relations: [{ from: 'src/Foo.ts#Foo', to: 'src/Foo.ts#Bar', kind: 'implements' }],
    });
    expect(result.symbols[0]?.external).toBe(false);
    expect(result.relations[0]?.weight).toBe(1);
    expect(languageProviderSchema.parse(manifest).mode).toBe('static');
  });
});
