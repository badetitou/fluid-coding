import type { LayoutDirection } from '@fluid-coding/contracts';
import { Segmented, type SegmentedOption } from '@/components/ui/segmented';

const options: SegmentedOption<LayoutDirection>[] = [
  { value: 'down', label: '↓ Down', title: 'Children under their parent' },
  { value: 'right', label: '→ Right', title: 'Children to the right of their parent' },
];

interface LayoutToggleProps {
  direction: LayoutDirection;
  onChange: (direction: LayoutDirection) => void;
}

/** Which way the trace tree grows: children under their parent, or to its right. */
export function LayoutToggle({ direction, onChange }: LayoutToggleProps) {
  return <Segmented value={direction} options={options} label="Trace layout" onChange={onChange} />;
}
