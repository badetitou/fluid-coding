import type { Miller, MillerEntry } from '@fluid-coding/contracts';
import { miller } from '../mock/miller';

/** Demo miller listing for `pnpm dev`: the same shape as /api/miller, built from the static fixture. */
export function mockMillerListing(query: URLSearchParams): Miller {
  const packageName = query.get('package') ?? miller.packages[0]?.name ?? '';
  const classes: MillerEntry[] = miller.classes.map((item) => ({
    key: item.name,
    name: item.name,
    file: `${packageName}/${item.name}.ts`,
    tags: item.tags,
  }));
  const requested = query.get('class');
  const selectedClass = classes.find((item) => item.key === requested)?.key ?? classes[0]?.key ?? null;
  const methods: MillerEntry[] = miller.methods.map((item) => ({
    key: item.name,
    name: item.name,
    file: selectedClass ? `${packageName}/${selectedClass}.ts` : '',
    tags: item.tags,
  }));
  return {
    packages: miller.packages,
    selectedPackage: packageName,
    classes,
    selectedClass,
    methods,
    file: selectedClass ? `${packageName}/${selectedClass}.ts` : null,
    code: miller.code,
  };
}
