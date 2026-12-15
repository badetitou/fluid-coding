mod agents;
mod analysis;
mod branches;
mod changes;
mod chat;
mod edit;
mod forge;
mod general;
mod inspect;
mod ledger;
mod model;
mod now;
mod now_fleet;
mod now_needs;
mod now_types;
mod plugins;
mod projects;
mod repo;
mod review;
mod review_state;
mod review_tabs;
mod review_verify;
mod session_analysis;
mod session_timeline;
mod session_trace;
mod sessions;
mod settings;
mod setup;
mod structure;
mod tags;
mod tags_providers;
#[cfg(test)]
mod tags_providers_tests;
#[cfg(test)]
mod tags_tests;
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
mod task_orchestrate;
mod task_pull_request;
mod task_pull_requests;
mod task_start;
mod tasks;
mod worktrees;

use axum::{
    Router,
    routing::{delete, get, post, put},
};

use crate::AppState;

pub(crate) use review_verify::MAX_CONCURRENT as MAX_CONCURRENT_VERIFICATIONS;
pub(crate) use task_forge::refresh_for_queue;
pub(crate) use task_local::mark_in_review;
pub(crate) use task_orchestrate::{children_of, start_child};
pub(crate) use task_pull_request::open_request;
pub(crate) use task_start::start_task_by_key;

#[cfg(test)]
mod forge_plugin_task_tests;
#[cfg(test)]
mod forge_plugin_tests;
#[cfg(test)]
mod forge_select_tests;
#[cfg(test)]
mod session_analysis_opencode_tests;
#[cfg(test)]
pub(crate) mod session_analysis_tests;
#[cfg(test)]
mod session_analysis_transcript_tests;
#[cfg(test)]
mod session_timeline_tests;
#[cfg(test)]
mod session_trace_tests;
#[cfg(test)]
mod task_tools_tests;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tool_servers_route_tests;

pub(crate) fn api(state: AppState) -> Router {
    Router::new()
        .route("/health", get(general::health))
        .route("/projects", get(projects::list).post(projects::create))
        .route("/projects/{id}", get(projects::get).patch(projects::update))
        .route("/projects/{id}/activate", post(projects::activate))
        .route("/projects/{id}/repos", get(projects::repos))
        .route("/repo", get(repo::get))
        .route("/worktrees", get(worktrees::list))
        .route("/review", get(review::get).post(review::select))
        .route(
            "/review/state",
            get(review_state::get).put(review_state::put),
        )
        .route("/review/ledger", get(ledger::get).put(ledger::put))
        .route("/review/ledger/view", post(ledger::view))
        .route("/review/verify", post(review_verify::post))
        .route("/review/tabs", get(review_tabs::list))
        .route("/plugins", get(plugins::list))
        .route("/tool-servers", get(plugins::tool_servers))
        .route("/plugins/marketplace", get(plugins::view))
        .route(
            "/plugins/settings",
            get(plugins::settings).put(plugins::update_settings),
        )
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
        .route("/session-analysis/trace", get(session_trace::trace))
        .route(
            "/session-analysis/timeline",
            get(session_timeline::timeline),
        )
        .route("/chat/sessions", get(chat::list).delete(chat::clear))
        .route(
            "/chat/sessions/{id}",
            get(chat::get).patch(chat::rename).delete(chat::delete),
        )
        .route("/inspect", get(inspect::inspect))
        .route("/model/status", get(model::status))
        .route("/model/analysis", get(model::analysis))
        .route("/model/refresh", post(model::refresh))
        .route(
            "/analysis/{id}/{result}",
            get(analysis::result).post(analysis::ask),
        )
        .route("/analysis/{id}/{result}/run", post(analysis::start))
        .route("/analysis/{id}/{result}/cancel", post(analysis::cancel))
        .route("/structure/matrix", get(structure::matrix))
        .route("/structure/graph", get(structure::graph))
        .route("/structure/impact", get(structure::impact))
        .route("/tags", get(tags::get).put(tags::put))
        .route("/tags/resolve", post(tags::resolve))
        .route("/tags/report", get(tags::report))
        .route("/tags/preview", post(tags::preview))
        .route("/tags/assignments", post(tags::assignments))
        .route("/tags/adopt", post(tags::adopt))
        .route("/tags/providers", get(tags_providers::list))
        .route("/tags/providers/{id}", put(tags_providers::update))
        .route(
            "/tags/providers/{id}/recompute",
            post(tags_providers::recompute),
        )
        .route("/now", get(now::get))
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
        .nest("/agents", agents::api())
        .nest("/setup", setup::api())
        .nest("/settings", settings::api())
        .nest("/forge", forge::api())
        .with_state(state)
}
