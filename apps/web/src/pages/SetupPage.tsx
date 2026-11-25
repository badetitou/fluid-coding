import { useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import type { PluginManifest } from '@fluid-coding/contracts';
import { PageHeader } from '../components/PageHeader';
import { ApplyBar } from '../components/setup/ApplyBar';
import { ChatForm } from '../components/setup/ChatForm';
import { DetectedProjectPanel } from '../components/setup/DetectedProjectPanel';
import { GuidedForm } from '../components/setup/GuidedForm';
import { PermissionConsent } from '../components/setup/PermissionConsent';
import { ReviewPanel } from '../components/setup/ReviewPanel';
import { SetupTabs } from '../components/setup/SetupTabs';
import { useSetup } from '../hooks/useSetup';
import { missingPermissions, requiredPermissions } from '../lib/setup';

export function SetupPage() {
  const navigate = useNavigate();
  const {
    state,
    setMode,
    patchGuided,
    setChatText,
    propose,
    editProposal,
    togglePlugin,
    setPermission,
    apply,
  } = useSetup();
  const proposal = state.proposal;
  const plugins: readonly PluginManifest[] = state.status?.availablePlugins ?? [];
  const required = proposal ? requiredPermissions(proposal, plugins) : [];
  const missing = proposal
    ? missingPermissions(proposal, state.allowedPermissions, plugins)
    : [];
  const applied = state.applied;

  useEffect(() => {
    if (!applied) return;
    const timer = window.setTimeout(() => {
      navigate(applied.launchPath || '/', { replace: true });
    }, 1800);
    return () => window.clearTimeout(timer);
  }, [applied, navigate]);

  return (
    <div className="page">
      <PageHeader
        eyebrow="first run · connect local workspace"
        title="Connect this project"
        description="fluid-coding was launched against the local project below. Refine the detected facts with a form or a sentence, then review and apply."
        actions={<SetupTabs value={state.mode} onChange={setMode} />}
      />

      {state.status === null ? <p className="panel-note">Reading the local setup status…</p> : null}
      {state.status?.detectedWorkspace ? (
        <DetectedProjectPanel workspace={state.status.detectedWorkspace} />
      ) : state.status ? (
        <p className="panel-note">
          No local project was detected from the launch directory. Enter its path manually below;
          the deterministic scan still decides the repositories and languages.
        </p>
      ) : null}
      {state.status?.needsSetup === false ? (
        <p className="panel-note">A project is already active. You can still create a new setup proposal.</p>
      ) : null}
      {state.error ? (
        <p className="task-error" role="alert">
          {state.error}
        </p>
      ) : null}
      {applied ? (
        <div className="dock-notice" role="status">
          Project <strong>{applied.projectId}</strong> is active. Opening the map…
          <button
            type="button"
            className="btn btn-small"
            onClick={() => navigate(applied.launchPath || '/', { replace: true })}
          >
            Go now
          </button>
        </div>
      ) : null}

      <div
        role="tabpanel"
        id={`setup-panel-${state.mode}`}
        aria-labelledby={`setup-tab-${state.mode}`}
      >
        {state.mode === 'guided' ? (
          <GuidedForm
            value={state.guided}
            plugins={plugins}
            busy={state.busy}
            onChange={patchGuided}
            onPropose={propose}
          />
        ) : (
          <ChatForm
            value={state.chatText}
            busy={state.busy}
            onChange={setChatText}
            onSend={propose}
          />
        )}
      </div>

      {proposal ? (
        <>
          <ReviewPanel
            proposal={proposal}
            plugins={plugins}
            onEdit={editProposal}
            onTogglePlugin={togglePlugin}
          />
          <PermissionConsent
            required={required}
            allowed={state.allowedPermissions}
            onChange={setPermission}
          />
          <ApplyBar
            canApply={missing.length === 0}
            applying={state.applying}
            reason={
              missing.length ? `Allow first: ${missing.join(', ')}` : undefined
            }
            onApply={apply}
          />
        </>
      ) : (
        <p className="panel-note">
          Propose a setup to review the project, repositories, plugins, questions and warnings here.
        </p>
      )}
    </div>
  );
}
