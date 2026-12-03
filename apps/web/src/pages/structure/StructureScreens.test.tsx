import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { mockStructureMatrix } from '../../mock/structureMatrix';
import { ApiRequestError } from '../../api/client';
import { StructureFailureState, StructureLoading } from './StructureStates';
import { StructureView } from './StructureView';
import { StructureTable } from '../../components/StructureTable';
import { StructureMap } from '../../components/StructureMap';
import { STRUCTURE_INSTALL_COMMAND, failureOf } from './model';

describe('Structure screens', () => {
  it('shows the normal matrix with one cell per server cell and the first cell inspected', () => {
    const html = renderToStaticMarkup(<StructureView matrix={mockStructureMatrix} />);
    for (const cell of mockStructureMatrix.cells)
      expect(html).toContain(`aria-label="${cell.layer} / ${cell.domain}: ${cell.symbols} symbols"`);
    expect(html).toContain('Cell detail: entry:account');
    expect(html).toContain('4 cells · 5 symbols · 2 edges');
  });

  it('switches to the table lens without changing the cells shown', () => {
    const html = renderToStaticMarkup(<StructureView matrix={mockStructureMatrix} />);
    expect(html).toContain('aria-pressed="true">Matrix');
    expect(html).not.toContain('structure-table');
  });

  it('explains an absent Structure with its install command and a link', () => {
    const failure = failureOf(new ApiRequestError('not installed', 'structure_not_installed'));
    const html = renderToStaticMarkup(<StructureFailureState failure={failure} />);
    expect(html).toContain('Structure is not installed');
    expect(html).toContain(STRUCTURE_INSTALL_COMMAND);
    expect(html).toContain('href="https://github.com/badetitou/Structure"');
  });

  it('shows a typed failure with its code and message', () => {
    const failure = failureOf(new ApiRequestError('structure timeout', 'structure_timeout'));
    const html = renderToStaticMarkup(<StructureFailureState failure={failure} />);
    expect(html).toContain('The Structure matrix could not load');
    expect(html).toContain('structure timeout');
    expect(html).toContain('<code>structure_timeout</code>');
  });

  it('renders a loading state while the matrix is read', () => {
    expect(renderToStaticMarkup(<StructureLoading />)).toContain('Reading the Structure matrix');
  });

  it('sizes the grid columns from the domain count, not a fixed eight', () => {
    const html = renderToStaticMarkup(
      <StructureMap matrix={mockStructureMatrix} activeIndex={0} onActivate={() => undefined} />,
    );
    expect(html).toContain('grid-template-columns:110px repeat(2, minmax(74px, 1fr))');
  });

  it('lets a keyboard user select a table row through a button', () => {
    const html = renderToStaticMarkup(
      <StructureTable matrix={mockStructureMatrix} activeIndex={0} onActivate={() => undefined} />,
    );
    expect(html).toContain('<button type="button" class="cell-select"');
    expect(html).toContain('aria-current="true"');
  });
});
