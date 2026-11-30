import type { TeamUsage } from '@fluid-coding/contracts';

type MemberUsage = TeamUsage['members'][number];
export type MemberStatus = 'ran' | 'failed' | 'not used' | 'not traced';

/** Untraced runs prove nothing, so no member claims "ran" or "not used" then. */
export function memberStatus(member: MemberUsage, traced: boolean): MemberStatus {
  if (!traced) return 'not traced';
  if (!member.ran) return 'not used';
  return member.failed ? 'failed' : 'ran';
}

export function memberTone(status: MemberStatus): 'good' | 'danger' | 'muted' {
  if (status === 'ran') return 'good';
  if (status === 'failed') return 'danger';
  return 'muted';
}
