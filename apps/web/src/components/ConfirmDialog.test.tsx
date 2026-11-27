import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ConfirmDialog } from './ConfirmDialog';

describe('ConfirmDialog', () => {
  it('offers a cancel and a labelled confirm action', () => {
    const markup = renderToStaticMarkup(
      <ConfirmDialog
        confirmation={{ title: 'Delete local:1?', message: 'It will be archived.', confirmLabel: 'Archive task' }}
        onConfirm={() => undefined}
        onCancel={() => undefined}
      />,
    );
    expect(markup).toContain('role="alertdialog"');
    expect(markup).toContain('Delete local:1?');
    expect(markup).toContain('>Cancel<');
    expect(markup).toContain('>Archive task<');
  });
});
