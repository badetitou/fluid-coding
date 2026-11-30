import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { MAX_ATTACHMENTS } from './attachmentModel';
import { AttachButton } from './AttachButton';

const render = (count: number, busy = false) =>
  renderToStaticMarkup(<AttachButton count={count} busy={busy} onPick={() => undefined} />);

describe('AttachButton', () => {
  it('is a labelled native button, so the keyboard reaches it and Enter or Space opens the picker', () => {
    const html = render(0);
    expect(html).toContain('<button');
    expect(html).toContain('type="button"');
    expect(html).toContain('aria-label="Attach a file"');
    expect(html).not.toContain('disabled');
  });

  it('is disabled while a pick is running and once the attachment limit is reached', () => {
    expect(render(0, true)).toContain('disabled');
    expect(render(MAX_ATTACHMENTS)).toContain('disabled');
    expect(render(MAX_ATTACHMENTS)).toContain(`Limit of ${MAX_ATTACHMENTS} attachments reached`);
  });
});
