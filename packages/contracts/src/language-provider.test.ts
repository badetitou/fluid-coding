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

  it('rejects a query without a path', () => {
    expect(languageQuerySchema.safeParse({ source: '' }).success).toBe(false);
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
