mod agents;
mod branches;
mod changes;
mod chat;
mod code_graph;
mod edit;
mod forge;
mod general;
mod languages;
mod miller;
mod model;
mod narrative;
mod now;
mod now_chat_cards;
mod now_health;
mod now_types;
mod plugins;
mod projects;
mod repo;
mod review;
mod review_tabs;
mod session_analysis;
mod sessions;
mod settings;
mod setup;
mod structure;
mod task_archive;
mod task_autowork;
mod task_chats;
mod task_checks;
mod task_comment;
mod task_discard;
mod task_drop;
mod task_fix_conflict;
mod task_forge;
mod task_intake;
mod task_intake_reply;
mod task_intake_set;
mod task_local;
mod task_merge;
mod task_pull_request;
mod task_pull_requests;
mod task_start;
mod tasks;
mod team_delegate;
mod teams;
mod teams_assistant;
mod tools;
mod worktrees;

use axum::{
    Router,
    routing::{delete, get, post},
};

use crate::AppState;

pub(crate) use task_forge::refresh_for_queue;
pub(crate) use task_local::mark_in_review;
pub(crate) use task_pull_request::open_request;
pub(crate) use task_start::start_task_by_key;

#[cfg(test)]
mod session_analysis_opencode_tests;
#[cfg(test)]
pub(crate) mod session_analysis_tests;
#[cfg(test)]
mod session_analysis_transcript_tests;
#[cfg(test)]
mod teams_assistant_tests;
#[cfg(test)]
mod teams_tests;
#[cfg(test)]
pub(crate) mod test_support;

pub(crate) fn api(state: AppState) -> Router {
    Router::new()
        .route("/health", get(general::health))
        .route("/projects", get(projects::list).post(projects::create))
        .route("/projects/{id}", get(projects::get).patch(projects::update))
        .route("/projects/{id}/activate", post(projects::activate))
        .route("/projects/{id}/repos", get(projects::repos))
        .route("/matrix", get(general::matrix))
        .route("/repo", get(repo::get))
        .route("/worktrees", get(worktrees::list))
        .route("/review", get(review::get).post(review::select))
        .route("/review/tabs", get(review_tabs::list))
        .route("/plugins/marketplace", get(plugins::view))
        .route("/plugins/{id}/install", post(plugins::install))
        .route("/plugins/{id}/enable", post(plugins::enable))
        .route("/plugins/{id}/disable", post(plugins::disable))
        .route("/branches/delete-preview", get(branches::preview))
        .route("/branches/delete", post(branches::delete))
        .route("/changes", get(changes::changes))
        .route("/checks", get(changes::checks))
        .route("/sessions", get(sessions::list).delete(sessions::clear))
        .route("/sessions/{id}", delete(sessions::delete))
        .route("/session-analysis", get(session_analysis::analyze))
        .route("/chat/sessions", get(chat::list).delete(chat::clear))
        .route(
            "/chat/sessions/{id}",
            get(chat::get).patch(chat::rename).delete(chat::delete),
        )
        .route("/chat/back-to-now", get(now_chat_cards::list))
        .route(
            "/chat/sessions/{id}/back-to-now",
            post(now_chat_cards::park),
        )
        .route(
            "/chat/sessions/{id}/back-to-now/archive",
            post(now_chat_cards::archive),
        )
        .route("/miller", get(miller::get))
        .route("/now", get(now::get))
        .route("/impact", get(general::impact))
        .route("/model/analysis", get(model::analysis))
        .route("/structure/matrix", get(structure::matrix))
        .route("/graph", get(general::graph))
        .route("/code-graph", get(code_graph::view))
        .route("/entity/{key}", get(general::entity))
        .route("/relations/{key}", get(general::relations))
        .route("/tags", get(general::tags).post(general::upsert_tag))
        .route("/teams", get(teams::get).put(teams::put))
        .route("/teams/assistant", post(teams_assistant::assist))
        .route("/runs/{run}/delegate", post(team_delegate::delegate))
        .route("/tools", get(tools::catalog))
        .route("/tasks", get(tasks::list_tasks).post(tasks::create_task))
        .route("/tasks/providers", get(tasks::task_providers))
        .route("/tasks/checks", get(task_checks::task_checks))
        .route("/tasks/intake", post(task_intake::intake))
        .route("/tasks/intake/{conversation_id}", get(task_intake::result))
        .route("/tasks/warnings", get(task_local::warnings))
        .route(
            "/tasks/{key}",
            get(tasks::get_task).patch(tasks::patch_task),
        )
        .route("/tasks/{key}/archive", post(task_archive::archive))
        .route("/tasks/{key}/restore", post(task_archive::restore))
        .route("/tasks/{key}/merge", post(task_merge::merge_and_close))
        .route("/tasks/{key}/discard", post(task_discard::discard))
        .route("/tasks/{key}/drop", post(task_drop::drop_on_column))
        .route("/tasks/{key}/start", post(task_start::start_task))
        .route("/tasks/{key}/comment", post(task_comment::comment_task))
        .route(
            "/tasks/{key}/fix-conflict",
            post(task_fix_conflict::fix_conflict),
        )
        .route(
            "/tasks/{key}/pull-requests",
            get(task_pull_requests::linked_pull_requests),
        )
        .route(
            "/tasks/{key}/pull-request",
            get(task_pull_request::offer).post(task_pull_request::open),
        )
        .route("/tasks/{key}/chats", get(task_chats::task_chats))
        .route("/tasks/{key}/brief", get(tasks::task_brief))
        .route("/tasks/{key}/local.md", get(tasks::task_local_markdown))
        .route("/edits", get(edit::list_patches))
        .route("/edits/propose", post(edit::propose_patch))
        .route("/edits/{id}", get(edit::get_patch))
        .route("/edits/{id}/apply", post(edit::apply_patch))
        .route("/checkpoints", get(edit::list_checkpoints))
        .route("/checkpoints/{id}/restore", post(edit::restore_checkpoint))
        .nest("/agents", agents::api())
        .nest("/narrative", narrative::api())
        .nest("/languages", languages::api())
        .nest("/setup", setup::api())
        .nest("/settings", settings::api())
        .nest("/forge", forge::api())
        .with_state(state)
}
