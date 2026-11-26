import { useEffect, useRef, useState } from 'react';
import type { PluginManifest } from '@fluid-coding/contracts';
import { PageHeader } from '../components/PageHeader';
import { ApplyBar } from '../components/setup/ApplyBar';
import { ChatForm } from '../components/setup/ChatForm';
import { DetailsReview } from '../components/setup/DetailsReview';
import { FolderField } from '../components/setup/FolderField';
import { FoundCard } from '../components/setup/FoundCard';
import { PermissionConsent } from '../components/setup/PermissionConsent';
import { SetupDetails } from '../components/setup/SetupDetails';
import { useSetup } from '../hooks/useSetup';
import { missingPermissions, requiredPermissions } from '../lib/setupCore';
import { canCreate, deriveFolderPhase, normalizeFolder } from '../lib/setupFolder';

export function SetupPage() {
  const setup = useSetup();
  const { state } = setup;
  const [folder, setFolder] = useState('');
  const [checked, setChecked] = useState<string | null>(null);
  const [detectError, setDetectError] = useState<string | null>(null);
  const prefilled = useRef(false);

  const proposal = state.proposal;
  const plugins: readonly PluginManifest[] = state.status?.availablePlugins ?? [];
  const phase = deriveFolderPhase({
    folder,
    checked,
    busy: state.busy,
    error: detectError,
    proposal,
  });
  const required = proposal ? requiredPermissions(proposal, plugins) : [];
  const missing = proposal ? missingPermissions(proposal, state.allowedPermissions, plugins) : [];
  const detected = phase.kind === 'detected' && proposal;
  const applied = state.applied;
  const launchRoot = state.status?.detectedWorkspace?.root ?? null;

  const detect = async (value?: string) => {
    const target = normalizeFolder(value ?? folder);
    if (!target || state.busy) return;
    if (target === checked && phase.kind === 'detected') return;
    setChecked(target);
    setDetectError(null);
    setDetectError(await setup.detect(target));
  };

  // Common case: the launch directory is already a project, so one click is enough.
  useEffect(() => {
    if (prefilled.current || !launchRoot) return;
    prefilled.current = true;
    setFolder(launchRoot);
    setChecked(launchRoot);
    void setup.detect(launchRoot).then(setDetectError);
  }, [launchRoot]);

  useEffect(() => {
    if (!applied) return;
    const timer = window.setTimeout(() => {
      window.location.assign(applied.launchPath || '/');
    }, 1800);
    return () => window.clearTimeout(timer);
  }, [applied]);

  const otherError = state.error && state.error !== detectError ? state.error : null;

  return (
    <div className="page">
      <PageHeader title="Create a project" />
      <div className="setup-one">
        {state.status === null && !state.error ? (
          <p className="panel-note" role="status">Reading the local setup status…</p>
        ) : null}
        <FolderField
          value={folder}
          phase={phase}
          onChange={setFolder}
          onDetect={(value) => void detect(value)}
        />
        {detected ? (
          <FoundCard name={phase.name} repoCount={phase.repoCount} languages={phase.languages} />
        ) : null}
        {otherError ? (
          <p className="task-error" role="alert">{otherError}</p>
        ) : null}
        <SetupDetails>
          {detected ? (
            <DetailsReview
              proposal={proposal}
              plugins={plugins}
              onEdit={setup.editProposal}
              onTogglePlugin={setup.togglePlugin}
            />
          ) : (
            <p className="panel-note">Name, plugins and questions appear once a folder is found.</p>
          )}
          <ChatForm
            value={state.chatText}
            busy={state.busy}
            onChange={setup.setChatText}
            onSend={setup.describe}
          />
        </SetupDetails>
        {detected ? (
          <PermissionConsent
            required={required}
            allowed={state.allowedPermissions}
            onChange={setup.setPermission}
          />
        ) : null}
        <ApplyBar
          canApply={canCreate(phase, missing.length, state.applying)}
          applying={state.applying}
          reason={missing.length ? `Allow first: ${missing.join(', ')}` : undefined}
          onApply={setup.apply}
        />
        {applied ? (
          <div className="dock-notice" role="status">
            Project <strong>{applied.projectId}</strong> is active. Opening the map…
            <button
              type="button"
              className="btn btn-small"
              onClick={() => window.location.assign(applied.launchPath || '/')}
            >
              Go now
            </button>
          </div>
        ) : null}
      </div>
    </div>
  );
}
