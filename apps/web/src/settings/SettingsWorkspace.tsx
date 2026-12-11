import { useState } from 'react';
import { apiMode } from '../api/client';
import { PageHeader } from '../components/PageHeader';
import { Pill } from '../components/Pill';
import { cn } from '@/lib/utils';
import { GeneralSettingsPanel, GeneralStatusBadge } from './GeneralSettingsPanel';
import { settingsHealthPill } from './healthState';
import { ProjectSettingsPanel } from './ProjectSettingsPanel';
import { railTab, settingsRail, type SettingsRailTab, type SettingsTab } from './model';
import { SettingsError } from './parts';
import { useGeneralSettings } from './useGeneralSettings';
import { useProjectSettings } from './useProjectSettings';
import { useSettingsHealth } from './useSettingsHealth';

interface SettingsWorkspaceProps {
  initialTab?: SettingsTab;
}

const railLabels: Record<SettingsRailTab, string> = { general: 'General', project: 'Project' };

export function SettingsWorkspace({ initialTab = 'general' }: SettingsWorkspaceProps) {
  const [tab, setTab] = useState<SettingsRailTab>(railTab(initialTab));
  const general = useGeneralSettings();
  const project = useProjectSettings();
  const health = useSettingsHealth();
  const healthPill = settingsHealthPill(health, apiMode);

  return (
    <div className="page settings-workspace">
      <PageHeader
        title="Settings"
        actions={
          <>
            {health.kind === 'error' ? <SettingsError>{health.message}</SettingsError> : null}
            {tab === 'general' && general.view ? (
              <GeneralStatusBadge saving={general.saving} saved={general.saved} />
            ) : null}
            <Pill tone={healthPill.tone} mono={false} title={healthPill.title}>
              {healthPill.label}
            </Pill>
          </>
        }
      />

      <div className="grid items-start gap-4 md:grid-cols-[10rem_minmax(0,1fr)]">
        <nav
          aria-label="Settings sections"
          className="flex gap-1 overflow-x-auto md:sticky md:top-2 md:flex-col"
        >
          {settingsRail.map((item) => (
            <button
              key={item}
              type="button"
              aria-current={tab === item ? 'page' : undefined}
              onClick={() => setTab(item)}
              className={cn(
                'rounded-md px-3 py-1.5 text-left text-sm font-medium whitespace-nowrap text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
                tab === item && 'bg-muted text-foreground',
              )}
            >
              {railLabels[item]}
            </button>
          ))}
        </nav>
        <div className="min-w-0 max-w-4xl">
          {tab === 'general' ? (
            <GeneralSettingsPanel controller={general} />
          ) : (
            <ProjectSettingsPanel controller={project} />
          )}
        </div>
      </div>
    </div>
  );
}
