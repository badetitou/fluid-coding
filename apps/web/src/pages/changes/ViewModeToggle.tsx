import type { ChangesViewMode } from '@fluid-coding/contracts';
import { Segmented, type SegmentedOption } from '@/components/ui/segmented';

const options: SegmentedOption<ChangesViewMode>[] = [
  { value: 'list', label: 'List', title: 'One row per changed file' },
  { value: 'tree', label: 'Tree', title: 'Group files by folder' },
];

interface ViewModeToggleProps {
  mode: ChangesViewMode;
  onChange(mode: ChangesViewMode): void;
}

export function ViewModeToggle({ mode, onChange }: ViewModeToggleProps) {
  return <Segmented value={mode} options={options} label="Changes view mode" onChange={onChange} />;
}
