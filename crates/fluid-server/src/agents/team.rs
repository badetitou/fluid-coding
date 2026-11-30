//! A Start work run by an agent team (ADR-0050): the members run one after the other in the task
//! worktree, each as its own turn of the task's conversation and through its own `AgentPort`.

use std::path::PathBuf;

use fluid_core::{AgentRequest, TeamRun, member_prompt};

use super::{Workdir, build_with_model, run_span::MemberTag, turn};

/// The request of member `index`: the first member's request with that member's prompt and model.
pub(crate) fn member_request(
    first: &AgentRequest,
    handoff: &str,
    team: &TeamRun,
    index: usize,
    previous_summary: Option<&str>,
) -> AgentRequest {
    AgentRequest {
        model: team
            .members
            .get(index)
            .and_then(|member| member.model.clone()),
        prompt: member_prompt(handoff, team, index, previous_summary),
        ..first.clone()
    }
}

/// Runs every member in order. `first` is the first member's request, whose pending turn already
/// exists; each next member opens its own pending turn with the previous member's summary. A member
/// that fails stops the team: the members after it do not run, and the task stays in progress.
pub(crate) async fn run_team(
    state: crate::AppState,
    team: TeamRun,
    first: AgentRequest,
    handoff: String,
    root: PathBuf,
) {
    let conversation_id = first.conversation_id.clone().unwrap_or_default();
    let mut summary: Option<String> = None;
    for (index, member) in team.members.iter().enumerate() {
        let request = if index == 0 {
            first.clone()
        } else {
            let request = member_request(&first, &handoff, &team, index, summary.as_deref());
            let opened = state.inner.chat_sessions.lock().await.start_run(
                &conversation_id,
                &member.provider_id,
                &request,
                &crate::time::now_iso(),
            );
            if let Err(error) = opened {
                tracing::error!(%conversation_id, member = %member.id, %error, "could not open the member's turn");
                return;
            }
            request
        };
        let agent = match build_with_model(
            &member.provider_id,
            member.model.as_deref(),
            &state.inner.settings_path,
            Some(Workdir::TaskWorktree(root.clone())),
        ) {
            Ok(agent) => agent,
            Err(error) => {
                let failure = format!("team member `{}` cannot run: {error}", member.id);
                turn::settle_failure(&state, &conversation_id, &failure, &crate::time::now_iso())
                    .await;
                return;
            }
        };
        let tag = MemberTag {
            team: &team.team_id,
            member: &member.id,
        };
        match turn::run_turn(
            &state,
            agent.as_ref(),
            &request,
            Some(root.clone()),
            Some(tag),
        )
        .await
        {
            Some(answer) => summary = Some(answer),
            None => return,
        }
    }
    turn::move_to_review(&state, &first).await;
}
