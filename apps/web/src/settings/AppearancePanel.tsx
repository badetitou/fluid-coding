import type { ChangesViewMode, RailPosition, ThemeId } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { ThemeSelect } from '../themes/ThemeSelect';
import { SettingRows } from './parts';
import { SegmentedRow } from './SegmentedRow';

interface AppearancePanelProps {
  theme: ThemeId;
  onTheme(id: ThemeId): void;
  railPosition: RailPosition;
  onRailPosition(value: RailPosition): void;
}

export function AppearancePanel(props: AppearancePanelProps) {
  return (
    <Panel title="Appearance">
      <SettingRows>
        <ThemeSelect value={props.theme} onChange={props.onTheme} />
        <SegmentedRow
          label="Navigation bar"
          description="Which side of the window the rail sits on."
          ariaLabel="Navigation bar position"
          options={[
            { value: 'left', label: 'Left', title: 'Put the navigation rail on the left' },
            { value: 'right', label: 'Right', title: 'Put the navigation rail on the right' },
          ]}
          value={props.railPosition}
          onChange={props.onRailPosition}
        />
      </SettingRows>
    </Panel>
  );
}

interface ChangesPanelProps {
  mode: ChangesViewMode;
  onMode(value: ChangesViewMode): void;
}

/** The Changes page layout is a core setting, not a plugin one. */
export function ChangesPanel({ mode, onMode }: ChangesPanelProps) {
  return (
    <Panel title="Changes">
      <SettingRows>
        <SegmentedRow
          label="Changes view"
          description="How changed files are listed."
          ariaLabel="Changes view mode"
          options={[
            { value: 'list', label: 'List', title: 'One row per changed file' },
            { value: 'tree', label: 'Tree', title: 'Group files by folder' },
          ]}
          value={mode}
          onChange={onMode}
        />
      </SettingRows>
    </Panel>
  );
}
