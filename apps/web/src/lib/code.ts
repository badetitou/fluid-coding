export interface MillerSelection {
  package: string;
  className: string;
  method: string;
}

export const defaultMillerSelection: MillerSelection = {
  package: 'src/tags',
  className: 'TagStore',
  method: 'applyTag',
};

export function selectionPath(selection: MillerSelection): string {
  return `${selection.package}/${selection.method}.ts`;
}
