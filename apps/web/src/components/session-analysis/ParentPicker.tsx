import { useEffect, useState } from 'react';
import { api } from '../../api/tasks';
import { parentOptions, type ParentOption } from '../../lib/parentOptions';
import { NativeSelect } from '@/components/ui/native-select';

interface ParentPickerProps {
  value: string;
  onChange: (parent: string) => void;
}

/** Selects a parent ticket: the analysis then shows all the sessions of its sub-tasks as one run. */
export function ParentPicker({ value, onChange }: ParentPickerProps) {
  const [options, setOptions] = useState<ParentOption[]>([]);
  useEffect(() => {
    let active = true;
    api.tasks().then(
      (tasks) => active && setOptions(parentOptions(tasks)),
      () => active && setOptions([]),
    );
    return () => {
      active = false;
    };
  }, []);
  if (options.length === 0 && !value) return null;
  return (
    <NativeSelect
      aria-label="Parent ticket"
      className="w-56"
      value={value}
      onChange={(event) => onChange(event.target.value)}
    >
      <option value="">Sessions: by selection</option>
      {options.map((option) => (
        <option key={option.key} value={option.key}>
          {option.label}
        </option>
      ))}
    </NativeSelect>
  );
}
