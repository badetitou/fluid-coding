import { useEffect, useState } from "react";
import { api } from "../../api/tasks";
import {
  optionsWithSelected,
  parentOptions,
  type ParentOption,
} from "../../lib/parentOptions";
import { NativeSelect } from "@/components/ui/native-select";

interface ParentPickerProps {
  value: string;
  onChange: (parent: string) => void;
}

/** Selects a parent ticket: the analysis then shows all the sessions of its sub-tasks as one run. */
export function ParentPicker({ value, onChange }: ParentPickerProps) {
  const [options, setOptions] = useState<ParentOption[]>([]);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let active = true;
    api.tasks().then(
      (tasks) => active && setOptions(parentOptions(tasks)),
      () => active && setFailed(true),
    );
    return () => {
      active = false;
    };
  }, []);
  const shown = optionsWithSelected(options, value);
  if (failed && !value)
    return (
      <span className="text-xs text-muted-foreground">
        Parent tickets unavailable
      </span>
    );
  if (shown.length === 0) return null;
  return (
    <>
      {failed ? (
        <span className="text-xs text-muted-foreground">
          Parent tickets unavailable
        </span>
      ) : null}
      <NativeSelect
        aria-label="Parent ticket"
        className="w-56"
        value={value}
        onChange={(event) => onChange(event.target.value)}
      >
        <option value="">Sessions: by selection</option>
        {shown.map((option) => (
          <option key={option.key} value={option.key}>
            {option.label}
          </option>
        ))}
      </NativeSelect>
    </>
  );
}
