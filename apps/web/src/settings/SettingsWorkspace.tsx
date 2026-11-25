import { useRef, useState, type KeyboardEvent } from 'react';
import { apiMode } from '../api/client';
import { PageHeader } from '../components/PageHeader';
import { Pill } from '../components/Pill';
import { AgentsPage } from '../pages/AgentsPage';
import { GeneralSettingsPanel } from './GeneralSettingsPanel';
import { ProjectSettingsPanel } from './ProjectSettingsPanel';
import { nextSettingsTab, settingsTabs, type SettingsTab } from './model';
import { useGeneralSettings } from './useGeneralSettings';
import { useProjectSettings } from './useProjectSettings';
import './settings.css';

interface SettingsWorkspaceProps {
  initialTab?: SettingsTab;
}

export function SettingsWorkspace({ initialTab = 'general' }: SettingsWorkspaceProps) {
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const buttons = useRef<Array<HTMLButtonElement | null>>([]);
  const general = useGeneralSettings();
  const project = useProjectSettings();

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    const next = nextSettingsTab(tab, event.key);
    if (!next) return;
    event.preventDefault();
    setTab(next);
    buttons.current[settingsTabs.indexOf(next)]?.focus();
  };

  return (
    <div className="page settings-workspace">
      <PageHeader
        eyebrow="settings · general, project and agents"
        title="Settings"
        description="General settings are machine-level LLM choices. Project settings describe the connected local checkout."
        actions={
          <Pill tone="accent" mono={false}>
            {apiMode === 'mock' ? 'demo data' : 'server connected'}
          </Pill>
        }
      />

      <div className="settings-tabs" role="tablist" aria-label="Settings sections">
        {settingsTabs.map((item, index) => (
          <button
            key={item}
            ref={(node) => {
              buttons.current[index] = node;
            }}
            type="button"
            role="tab"
            id={`settings-tab-${item}`}
            aria-controls={`settings-panel-${item}`}
            aria-selected={tab === item}
            tabIndex={tab === item ? 0 : -1}
            className="settings-tab"
            data-active={tab === item}
            onClick={() => setTab(item)}
            onKeyDown={onKeyDown}
          >
            {item === 'general' ? 'General' : item === 'project' ? 'Project' : 'Agents'}
          </button>
        ))}
      </div>

      <div
        role="tabpanel"
        id={`settings-panel-${tab}`}
        aria-labelledby={`settings-tab-${tab}`}
        className="settings-tabpanel"
      >
        {tab === 'general' ? (
          <GeneralSettingsPanel controller={general} />
        ) : tab === 'project' ? (
          <ProjectSettingsPanel view={project.view} />
        ) : (
          <AgentsPage embedded />
        )}
      </div>
    </div>
  );
}
