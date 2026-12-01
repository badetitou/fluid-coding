import { describe, expect, it } from 'vitest';
import {
  TRUST_MODE_VALUES,
  agentRequestSchema,
  chatSessionSchema,
  projectSettingsSchema,
  repoSchema,
  setupGuidedInputSchema,
  trustModeSchema,
} from './index';

const LEGACY = ['propose', 'edit'] as const;

function refusal(result: { success: boolean; error?: { issues: { message: string }[] } }): string {
  expect(result.success).toBe(false);
  return result.error?.issues.map((issue) => issue.message).join('\n') ?? '';
}

describe('trust modes (ADR-0058)', () => {
  it('accepts task, ask and auto, with task as the default everywhere', () => {
    expect(TRUST_MODE_VALUES).toEqual(['task', 'ask', 'auto']);
    for (const mode of TRUST_MODE_VALUES) expect(trustModeSchema.parse(mode)).toBe(mode);
    expect(agentRequestSchema.parse({ taskKey: 'local:1', prompt: 'x' }).trust).toBe('task');
    expect(projectSettingsSchema.parse({}).defaultTrust).toBe('task');
    expect(setupGuidedInputSchema.parse({}).trust).toBe('task');
  });

  it.each(LEGACY)('refuses legacy `%s` naming it and the accepted values', (legacy) => {
    const messages = [
      refusal(trustModeSchema.safeParse(legacy)),
      refusal(agentRequestSchema.safeParse({ taskKey: 'local:1', prompt: 'x', trust: legacy })),
      refusal(projectSettingsSchema.safeParse({ defaultTrust: legacy })),
      refusal(repoSchema.safeParse({ key: 'core', path: '.', trust: legacy })),
      refusal(setupGuidedInputSchema.safeParse({ trust: legacy })),
      refusal(
        chatSessionSchema.safeParse({
          id: 's',
          title: 't',
          createdAt: 'now',
          updatedAt: 'now',
          taskKey: 'local:1',
          agent: 'fake',
          trust: legacy,
          turns: [],
        }),
      ),
    ];
    for (const message of messages) {
      expect(message).toContain(`\`${legacy}\``);
      expect(message).toContain('task, ask, auto');
    }
  });
});
