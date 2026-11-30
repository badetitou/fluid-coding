import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import type { Team } from '@fluid-coding/contracts';
import type { TeamPickerController } from '../../hooks/useTeamPicker';
import { TeamPicker } from './TeamPicker';

const core: Team = {
  id: 'core', name: 'Core', lead: 'rev',
  members: [
    { id: 'dev', role: 'implementer', providerId: 'opencode' },
    { id: 'rev', role: 'reviewer', providerId: 'claude' },
  ],
};

const picker = (overrides: Partial<TeamPickerController>): TeamPickerController => ({
  status: 'ready', teams: [core], team: null, error: null, notice: null,
  select: () => undefined, dismissNotice: () => undefined, reload: () => undefined, ...overrides,
});

const render = (value: TeamPickerController) =>
  renderToStaticMarkup(<MemoryRouter><TeamPicker picker={value} /></MemoryRouter>);

describe('TeamPicker', () => {
  it('offers No team first and the project teams after', () => {
    const html = render(picker({}));
    expect(html).toContain('aria-label="Team"');
    expect(html.indexOf('No team')).toBeLessThan(html.indexOf('Core'));
    expect(html).not.toContain('Lead:');
  });

  it('names the lead of the chosen team', () => {
    expect(render(picker({ team: core }))).toContain('Lead: reviewer (claude)');
  });

  it('links to the Teams page when the project has none', () => {
    const html = render(picker({ teams: [] }));
    expect(html).toContain('href="/teams"');
    expect(html).not.toContain('<select');
  });

  it('disables the select with a reason without a project and while loading', () => {
    expect(render(picker({ status: 'no-project', teams: [] }))).toMatch(/<select[^>]*disabled/);
    expect(render(picker({ status: 'no-project', teams: [] }))).toContain('Teams need a configured project');
    expect(render(picker({ status: 'loading', teams: [] }))).toContain('Loading teams');
  });

  it('offers a retry when the teams could not be loaded', () => {
    const html = render(picker({ status: 'error', error: '/teams failed: 500' }));
    expect(html).toContain('teams unavailable');
    expect(html).toContain('/teams failed: 500');
  });

  it('says once that the chosen team disappeared', () => {
    const html = render(picker({ notice: 'Team "core" no longer exists. Runs use no team.' }));
    expect(html).toContain('role="status"');
    expect(html).toContain('no longer exists');
  });
});
