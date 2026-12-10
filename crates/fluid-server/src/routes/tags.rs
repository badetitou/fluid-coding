//! `/api/tags` (ADR-0070): the definitions (`GET`, `PUT`), `POST /resolve`, `GET /report`, `POST /preview`,
//! `POST /assignments` and `POST /adopt`. The rules are in `fluid_core::tags`; the file is
//! `.fluid/tags.json` (`fluid_index`). Providers are in `tags_providers.rs`.

use axum::{Json, extract::State, http::StatusCode, response::IntoResponse, response::Response};
use fluid_core::{
    PluginConsumes, RulePreview, TAG_DEFINITIONS_VERSION, TagAdoptRequest, TagAssignment,
    TagAssignmentAction, TagAssignmentRequest, TagCatalog, TagConsumer, TagDefinitions, TagInvalid,
    TagPreviewRequest, TagReport, TagResolveRequest, TagResolveResponse, adopt_provided,
    build_catalog, build_report, preview_rule, unique_id,
};

use crate::{
    AppState,
    error::ApiError,
    projects::configured_project,
    tags::{self, Refusal},
};

/// Keys one `resolve` call may ask for.
const MAX_RESOLVE_KEYS: usize = 5_000;
/// Entities listed in a rule preview.
const PREVIEW_SAMPLE: usize = 8;

fn refused(refusal: Refusal) -> Response {
    match refusal {
        Refusal::Invalid(errors) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(TagInvalid::new(errors)),
        )
            .into_response(),
        Refusal::Api(error) => error.into_response(),
    }
}

pub(super) async fn catalog(
    state: &AppState,
    root: &std::path::Path,
    defs: TagDefinitions,
) -> Result<TagCatalog, ApiError> {
    let project = configured_project(state).await?;
    let model_root = crate::model_service::project_root(&project);
    let members = tokio::task::spawn_blocking(move || fluid_index::workspace_members(&model_root))
        .await
        .map_err(|error| ApiError::internal(format!("tag task stopped: {error}")))?;
    let providers = tags::statuses(state, root, &defs).await;
    let provided = tags::provided_sets(root).await;
    let live: Vec<_> = provided
        .into_iter()
        .filter(|set| providers.iter().any(|p| p.id == set.provider))
        .collect();
    let plugins = state.plugins().await;
    let consumers = plugins
        .registry
        .all_manifests()
        .into_iter()
        .filter(|m| m.consumes(PluginConsumes::Tags))
        .map(|m| TagConsumer {
            enabled: plugins.registry.is_bound(&m.id),
            id: m.id,
            label: m.label,
        })
        .collect();
    Ok(build_catalog(defs, &live, providers, consumers, &members))
}

/// `GET /api/tags`.
pub(crate) async fn get(State(state): State<AppState>) -> Result<Json<TagCatalog>, ApiError> {
    let root = tags::project_root(&state).await?;
    let defs = tags::read_defs(&root).await?;
    Ok(Json(catalog(&state, &root, defs).await?))
}

/// `PUT /api/tags`: replaces the definitions. Invalid ones (a bad glob or regex, a dangling id) are a 422
/// `tags_invalid` listing every problem; nothing is written.
pub(crate) async fn put(
    State(state): State<AppState>,
    Json(defs): Json<TagDefinitions>,
) -> Result<Response, ApiError> {
    if defs.version != TAG_DEFINITIONS_VERSION {
        return Err(ApiError::unprocessable(format!(
            "tag definitions are version {TAG_DEFINITIONS_VERSION}"
        )));
    }
    let root = tags::project_root(&state).await?;
    match tags::replace_defs(&root, defs).await {
        Ok(saved) => Ok(Json(catalog(&state, &root, saved).await?).into_response()),
        Err(refusal) => Ok(refused(refusal)),
    }
}

/// `POST /api/tags/resolve`: the tags of these Model entity keys, with their origin.
pub(crate) async fn resolve(
    State(state): State<AppState>,
    Json(request): Json<TagResolveRequest>,
) -> Result<Json<TagResolveResponse>, ApiError> {
    if request.keys.len() > MAX_RESOLVE_KEYS {
        return Err(ApiError::unprocessable(format!(
            "ask for at most {MAX_RESOLVE_KEYS} keys at a time"
        )));
    }
    let root = tags::project_root(&state).await?;
    let computed = tags::computed(&state.inner.model, &root).await?;
    Ok(Json(TagResolveResponse {
        generation: computed.generation.clone(),
        tags: computed.resolution.select(&request.keys),
    }))
}

/// `GET /api/tags/report`: counts, conflicts, unmatched entities, rule outcomes and orphans.
pub(crate) async fn report(State(state): State<AppState>) -> Result<Json<TagReport>, ApiError> {
    let root = tags::project_root(&state).await?;
    let computed = tags::computed(&state.inner.model, &root).await?;
    Ok(Json(build_report(&computed.input(), &computed.resolution)))
}

/// `POST /api/tags/preview`: what one unsaved rule would reach. A bad pattern is in `error`, not a 4xx.
pub(crate) async fn preview(
    State(state): State<AppState>,
    Json(request): Json<TagPreviewRequest>,
) -> Result<Json<RulePreview>, ApiError> {
    let root = tags::project_root(&state).await?;
    let computed = tags::computed(&state.inner.model, &root).await?;
    let facts = computed.facts.clone();
    let preview = tokio::task::spawn_blocking(move || {
        preview_rule(&request.spec, &request.scope, &facts, PREVIEW_SAMPLE)
    })
    .await
    .map_err(|error| ApiError::internal(format!("tag task stopped: {error}")))?;
    Ok(Json(preview))
}

fn toggle(list: &mut Vec<TagAssignment>, item: TagAssignment, present: bool) {
    let at = list.iter().position(|existing| *existing == item);
    match (present, at) {
        (true, None) => list.push(item),
        (false, Some(index)) => {
            list.remove(index);
        }
        _ => {}
    }
}

/// `POST /api/tags/assignments`: assign, unassign, exclude or include one tag on one entity.
pub(crate) async fn assignments(
    State(state): State<AppState>,
    Json(request): Json<TagAssignmentRequest>,
) -> Result<Response, ApiError> {
    if request.entity.trim().is_empty() || request.tag_id.trim().is_empty() {
        return Err(ApiError::unprocessable("name a tag and an entity"));
    }
    let root = tags::project_root(&state).await?;
    let item = TagAssignment {
        tag_id: request.tag_id,
        entity: request.entity,
    };
    let result = tags::mutate_defs(&root, |defs| {
        match request.action {
            TagAssignmentAction::Assign => toggle(&mut defs.assignments, item, true),
            TagAssignmentAction::Unassign => toggle(&mut defs.assignments, item, false),
            TagAssignmentAction::Exclude => toggle(&mut defs.exclusions, item, true),
            TagAssignmentAction::Include => toggle(&mut defs.exclusions, item, false),
        }
        Ok(())
    })
    .await;
    Ok(match result {
        Ok(saved) => Json(saved).into_response(),
        Err(refusal) => refused(refusal),
    })
}

/// `POST /api/tags/adopt`: snapshots a provided tag into an editable tag of one of the user's concepts.
pub(crate) async fn adopt(
    State(state): State<AppState>,
    Json(request): Json<TagAdoptRequest>,
) -> Result<Response, ApiError> {
    let root = tags::project_root(&state).await?;
    let sets = tags::provided_sets(&root).await;
    let Some(set) = sets
        .iter()
        .find(|set| set.tags.iter().any(|t| t.id == request.tag_id))
    else {
        return Err(ApiError::not_found("no provider holds that tag"));
    };
    let result = tags::mutate_defs(&root, |defs| {
        let target = defs.concepts.iter().find(|c| c.id == request.concept_id);
        if target.is_none_or(|concept| concept.generator.is_some()) {
            return Err(Refusal::Api(ApiError::unprocessable(
                "adopt into one of your own concepts that has no generator",
            )));
        }
        let name = set
            .tags
            .iter()
            .find(|t| t.id == request.tag_id)
            .map_or("tag", |t| t.name.as_str());
        let id = unique_id(name, |id| defs.tags.iter().any(|t| t.id == id));
        let (tag, assigned) = adopt_provided(set, &request.tag_id, &request.concept_id, &id)
            .map_err(|error| Refusal::Invalid(vec![error]))?;
        defs.tags.push(tag);
        defs.assignments.extend(assigned);
        Ok(())
    })
    .await;
    Ok(match result {
        Ok(saved) => Json(catalog(&state, &root, saved).await?).into_response(),
        Err(refusal) => refused(refusal),
    })
}
