import { Panel } from '../components/Panel';
import { SettingsNote, SwitchRow } from './parts';
import type { TracingDraft } from './model';

interface SessionAnalysisPanelProps {
  tracing: TracingDraft;
  onTracing(patch: Partial<TracingDraft>): void;
}

export function SessionAnalysisPanel({ tracing, onTracing }: SessionAnalysisPanelProps) {
  return (
    <Panel title="Session analysis" subtitle="machine-level · applied as you change it">
      <SwitchRow
        id="trace-sessions"
        label="Record local agent traces"
        checked={tracing.sessionTracing}
        onChange={(checked) => onTracing({ sessionTracing: checked })}
      />
      <SwitchRow
        id="trace-content"
        label="Capture prompts and tool content"
        checked={tracing.captureGenAiContent}
        onChange={(checked) => onTracing({ captureGenAiContent: checked })}
      />
      <SettingsNote className="mt-1.5">
        Traces are stored in <code>.fluid-coding/traces/</code> and never leave the machine. Prompt
        and tool payloads stay off unless you opt in.
      </SettingsNote>
    </Panel>
  );
}

interface BranchesPanelProps {
  confirm: boolean;
  onConfirm(value: boolean): void;
}

export function BranchesPanel({ confirm, onConfirm }: BranchesPanelProps) {
  return (
    <Panel title="Branches" subtitle="machine-level · applied as you change it">
      <SwitchRow
        id="confirm-branch-delete"
        label="Do you want to confirm each time"
        checked={confirm}
        onChange={onConfirm}
      />
      <SettingsNote className="mt-1.5">
        Deleting a branch from the branch selector removes its local branch and worktree
        permanently. The remote branch is never touched.
      </SettingsNote>
    </Panel>
  );
}
