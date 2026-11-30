import { describe, expect, it } from 'vitest';
import { memberStatus, memberTone } from './model';

const member = { id: 'm', role: 'Coder', providerId: 'claude-code', ran: false, failed: false };

describe('team member status', () => {
  it('reads ran, failed and not used from a traced run', () => {
    expect(memberStatus({ ...member, ran: true }, true)).toBe('ran');
    expect(memberStatus({ ...member, ran: true, failed: true }, true)).toBe('failed');
    expect(memberStatus(member, true)).toBe('not used');
  });

  it('claims nothing when tracing was off', () => {
    expect(memberStatus({ ...member, ran: true }, false)).toBe('not traced');
    expect(memberStatus(member, false)).toBe('not traced');
  });

  it('maps tone', () => {
    expect(memberTone('ran')).toBe('good');
    expect(memberTone('failed')).toBe('danger');
    expect(memberTone('not traced')).toBe('muted');
  });
});
