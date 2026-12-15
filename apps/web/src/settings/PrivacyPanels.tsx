import { Panel } from "../components/Panel";
import { SettingRows, SwitchRow } from "./parts";
import { toggleLevel, type TracingDraft } from "./model";
import type { CaptureLevel } from "@fluid-coding/contracts";

const LEVEL_ROWS: {
  level: CaptureLevel;
  label: string;
  description: string;
}[] = [
  {
    level: "messages",
    label: "Capture prompts and replies",
    description: "Messages and system instructions. Off unless you opt in.",
  },
  {
    level: "tool-args",
    label: "Capture tool arguments",
    description: "What the agent passes to a tool. Off unless you opt in.",
  },
  {
    level: "results",
    label: "Capture tool results",
    description: "What a tool returns. Off unless you opt in.",
  },
];

interface SessionAnalysisPanelProps {
  tracing: TracingDraft;
  onTracing(patch: Partial<TracingDraft>): void;
}

export function SessionAnalysisPanel({
  tracing,
  onTracing,
}: SessionAnalysisPanelProps) {
  return (
    <Panel title="Session analysis">
      <SettingRows>
        <SwitchRow
          id="trace-sessions"
          label="Record local agent traces"
          description="Stored in .fluid-coding/traces/, never leaves this machine."
          checked={tracing.sessionTracing}
          onChange={(checked) => onTracing({ sessionTracing: checked })}
        />
        {LEVEL_ROWS.map((row) => (
          <SwitchRow
            key={row.level}
            id={`trace-content-${row.level}`}
            label={row.label}
            description={row.description}
            checked={tracing.captureContent.includes(row.level)}
            onChange={(checked) =>
              onTracing({
                captureContent: toggleLevel(
                  tracing.captureContent,
                  row.level,
                  checked,
                ),
              })
            }
          />
        ))}
      </SettingRows>
    </Panel>
  );
}

interface BranchesPanelProps {
  confirm: boolean;
  onConfirm(value: boolean): void;
  cleanupOnClose: boolean;
  onCleanupOnClose(value: boolean): void;
}

export function BranchesPanel({
  confirm,
  onConfirm,
  cleanupOnClose,
  onCleanupOnClose,
}: BranchesPanelProps) {
  return (
    <Panel title="Branches">
      <SettingRows>
        <SwitchRow
          id="confirm-branch-delete"
          label="Confirm before deleting"
          description="Deleting removes the local branch and worktree, never the remote."
          checked={confirm}
          onChange={onConfirm}
        />
        <SwitchRow
          id="cleanup-closed-issue-branches"
          label="Clean up when an issue closes"
          description="Closing an issue removes its worktree and branch when the branch is merged and nothing is uncommitted. Otherwise both are kept and you are told why."
          checked={cleanupOnClose}
          onChange={onCleanupOnClose}
        />
      </SettingRows>
    </Panel>
  );
}
