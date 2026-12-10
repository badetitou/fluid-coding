import type { ChangesViewMode, RailPosition, ThemeId } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { ThemeSelect } from '../themes/ThemeSelect';
import { SettingsNote } from './parts';
import { SegmentedRow } from './SegmentedRow';

interface AppearancePanelProps {
  theme: ThemeId;
  onTheme(id: ThemeId): void;
  railPosition: RailPosition;
  onRailPosition(value: RailPosition): void;
  changesViewMode: ChangesViewMode;
  onChangesViewMode(value: ChangesViewMode): void;
}

export function AppearancePanel(props: AppearancePanelProps) {
  return (
    <Panel title="Appearance" subtitle="machine-level · applied as you change it">
      <ThemeSelect value={props.theme} onChange={props.onTheme} />
      <SegmentedRow
        label="Navigation bar"
        ariaLabel="Navigation bar position"
        options={[
          { value: 'left', label: 'Left', title: 'Put the navigation rail on the left' },
          { value: 'right', label: 'Right', title: 'Put the navigation rail on the right' },
        ]}
        value={props.railPosition}
        onChange={props.onRailPosition}
      />
      <SegmentedRow
        label="Changes view"
        ariaLabel="Changes view mode"
        options={[
          { value: 'list', label: 'List', title: 'One row per changed file' },
          { value: 'tree', label: 'Tree', title: 'Group files by folder' },
        ]}
        value={props.changesViewMode}
        onChange={props.onChangesViewMode}
      />
      <SettingsNote className="mt-1.5">
        Theme tokens come from fluid’s design system, including both badetitou modes. The choice
        applies immediately and is stored outside the project.
      </SettingsNote>
    </Panel>
  );
}
