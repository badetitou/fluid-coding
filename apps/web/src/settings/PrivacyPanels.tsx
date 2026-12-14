import { Panel } from '../components/Panel';
import { SettingRows, SwitchRow } from './parts';
import type { TracingDraft } from './model';

interface SessionAnalysisPanelProps {
  tracing: TracingDraft;
  onTracing(patch: Partial<TracingDraft>): void;
}

export function SessionAnalysisPanel({ tracing, onTracing }: SessionAnalysisPanelProps) {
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
        <SwitchRow
          id="trace-content"
          label="Capture prompts and tool content"
          description="Off unless you opt in."
          checked={tracing.captureGenAiContent}
          onChange={(checked) => onTracing({ captureGenAiContent: checked })}
        />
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
