import { useState } from 'react';
import { apiMode } from '../api/client';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { PageHeader } from '../components/PageHeader';
import { Pill } from '../components/Pill';
import { AgentsPage } from '../pages/AgentsPage';
import { GeneralSettingsPanel } from './GeneralSettingsPanel';
import { settingsHealthPill } from './healthState';
import { ProjectSettingsPanel } from './ProjectSettingsPanel';
import { settingsTabs, type SettingsTab } from './model';
import { SettingsError } from './parts';
import { useGeneralSettings } from './useGeneralSettings';
import { useProjectSettings } from './useProjectSettings';
import { useSettingsHealth } from './useSettingsHealth';

interface SettingsWorkspaceProps {
  initialTab?: SettingsTab;
}

const tabLabels: Record<SettingsTab, string> = { general: 'General', project: 'Project', agents: 'Agents' };

export function SettingsWorkspace({ initialTab = 'general' }: SettingsWorkspaceProps) {
  const [tab, setTab] = useState<SettingsTab>(initialTab);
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
            <Pill tone={healthPill.tone} mono={false} title={healthPill.title}>
              {healthPill.label}
            </Pill>
          </>
        }
      />

      <Tabs value={tab} onValueChange={(value) => setTab(value as SettingsTab)} className="gap-4">
        <TabsList variant="line" aria-label="Settings sections" className="w-full justify-start overflow-x-auto border-b">
          {settingsTabs.map((item) => (
            <TabsTrigger key={item} value={item} className="flex-none px-4">
              {tabLabels[item]}
            </TabsTrigger>
          ))}
        </TabsList>
        <TabsContent value="general">
          <GeneralSettingsPanel controller={general} />
        </TabsContent>
        <TabsContent value="project">
          <ProjectSettingsPanel controller={project} />
        </TabsContent>
        <TabsContent value="agents">
          <div className="grid gap-4">
            <AgentsPage embedded />
          </div>
        </TabsContent>
      </Tabs>
    </div>
  );
}
