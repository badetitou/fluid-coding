//! The ACP client for one run: what it declares to the agent, which agent requests it answers, and
//! the conversation itself (`initialize`, `session/new`, `session/prompt`, `session/cancel`).

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError, atomic::AtomicU64},
};

use agent_client_protocol::{
    Agent, ByteStreams, Client, UntypedMessage,
    schema::ProtocolVersion,
    v1::{
        ConnectionTo,
        schema::{
            CancelNotification, ClientCapabilities, ContentBlock, CreateElicitationRequest,
            ElicitationCapabilities, ElicitationFormCapabilities, FileSystemCapabilities,
            Implementation, InitializeRequest, NewSessionRequest, PromptRequest,
            ReadTextFileRequest, ReadTextFileResponse, RequestPermissionOutcome,
            RequestPermissionRequest, RequestPermissionResponse, SelectedPermissionOutcome,
            SessionConfigOption, SetSessionConfigOptionRequest, SetSessionModeRequest, StopReason,
            TextContent, WriteTextFileRequest, WriteTextFileResponse,
        },
    },
};
use fluid_core::{AgentEvent, AgentProgress};
use tokio::sync::{Mutex as AsyncMutex, watch};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

use super::{elicit, fs, mode, model, permission, process::Pipes, questions, update};
use crate::agents::access::Access;

/// Everything the request handlers need, cloned into each of them.
#[derive(Clone)]
pub(super) struct Shared {
    pub(super) access: Access,
    pub(super) root: PathBuf,
    pub(super) progress: Option<Arc<dyn AgentProgress>>,
    /// The agent's message text so far; the final answer is parsed from it.
    pub(super) text: Arc<Mutex<String>>,
    mapper: Arc<Mutex<update::Mapper>>,
    pub(super) inbox: Arc<AsyncMutex<questions::Inbox>>,
    pub(super) cancelled: watch::Receiver<bool>,
    pub(super) next_question: Arc<AtomicU64>,
}

impl Shared {
    pub(super) fn new(
        access: Access,
        root: PathBuf,
        progress: Option<Arc<dyn AgentProgress>>,
        inbox: questions::Inbox,
        cancelled: watch::Receiver<bool>,
    ) -> Self {
        Self {
            access,
            root,
            progress,
            text: Arc::default(),
            mapper: Arc::default(),
            inbox: Arc::new(AsyncMutex::new(inbox)),
            cancelled,
            next_question: Arc::default(),
        }
    }

    pub(super) fn emit(&self, event: AgentEvent) {
        if let AgentEvent::Text(text) = &event {
            self.text
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push_str(text);
        }
        if let Some(progress) = &self.progress {
            progress.emit(event);
        }
    }

    fn is_cancelled(&self) -> bool {
        *self.cancelled.borrow()
    }

    pub(super) fn answer_text(&self) -> String {
        self.text
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// What the turn produced besides its text.
pub(super) struct Turn {
    pub(super) stop: StopReason,
}

/// The capabilities fluid declares: file reads and writes it serves itself, and form questions. No
/// terminal: shell execution stays with the agent.
fn capabilities() -> ClientCapabilities {
    ClientCapabilities::new()
        .fs(FileSystemCapabilities::new()
            .read_text_file(true)
            .write_text_file(true))
        .terminal(false)
        .elicitation(ElicitationCapabilities::new().form(ElicitationFormCapabilities::new()))
}

/// Runs the whole conversation over the agent's pipes. Ends when the turn's stop reason arrives, or
/// with an error when the agent closes its pipes or breaks the protocol.
pub(super) async fn converse(
    (stdin, stdout): Pipes,
    shared: Shared,
    prompt: String,
    model_wanted: Option<String>,
) -> Result<Turn, agent_client_protocol::Error> {
    let transport = ByteStreams::new(stdin.compat_write(), stdout.compat());
    let on_update = shared.clone();
    let on_permission = shared.clone();
    let on_read = shared.clone();
    let on_write = shared.clone();
    let on_question = shared.clone();
    let main = shared.clone();
    Client
        .v1()
        .name("fluid-coding")
        .on_receive_notification(
            async move |message: UntypedMessage, _cx| {
                // Typed parsing would fail the connection on an update this crate does not know.
                if message.method == "session/update" {
                    let events = on_update
                        .mapper
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .params(&message.params);
                    for event in events {
                        on_update.emit(event);
                    }
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                let kind = request.tool_call.fields.kind;
                let chosen = if on_permission.is_cancelled() {
                    None
                } else {
                    permission::choose(on_permission.access, kind, &request.options)
                };
                tracing::debug!(?kind, access = ?on_permission.access, answered = chosen.is_some(), "ACP permission request");
                let outcome = chosen.map_or(RequestPermissionOutcome::Cancelled, |id| {
                    RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(id))
                });
                responder.respond(RequestPermissionResponse::new(outcome))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: ReadTextFileRequest, responder, _cx| {
                match fs::read(&on_read.root, &request.path, request.line, request.limit) {
                    Ok(content) => responder.respond(ReadTextFileResponse::new(content)),
                    Err(error) => responder.respond_with_error(fs_error(&error)),
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: WriteTextFileRequest, responder, _cx| {
                match fs::write(&on_write.root, on_write.access, &request.path, &request.content) {
                    Ok(()) => responder.respond(WriteTextFileResponse::new()),
                    Err(error) => responder.respond_with_error(fs_error(&error)),
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: CreateElicitationRequest, responder, cx| {
                let shared = on_question.clone();
                // The user may take a while: answer from a task, so updates keep streaming meanwhile.
                cx.spawn(async move { elicit::ask(shared, request, responder).await })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(transport, async move |cx: ConnectionTo<Agent>| {
            let init = InitializeRequest::new(ProtocolVersion::V1)
                .client_capabilities(capabilities())
                .client_info(Implementation::new("fluid-coding", env!("CARGO_PKG_VERSION")));
            cx.send_request(init).block_task().await?;
            // No MCP server is declared yet: the ADR-0031 tool server does not exist.
            let session = cx
                .send_request(NewSessionRequest::new(main.root.clone()))
                .block_task()
                .await?;
            let id = session.session_id.clone();
            main.emit(AgentEvent::Session(id.to_string()));
            // Before any prompt: an agent in a self-deciding mode must ask fluid first (ADR-0040).
            if let Some(mode) = mode::select(session.modes.as_ref(), main.access) {
                cx.send_request(SetSessionModeRequest::new(id.clone(), mode))
                    .block_task()
                    .await?;
            }
            if let Some(wanted) = &model_wanted {
                let advertised = session.config_options.as_deref().unwrap_or_default();
                apply_model(&cx, &id, advertised, wanted).await;
            }
            let content = ContentBlock::Text(TextContent::new(prompt));
            let turn = cx
                .send_request(PromptRequest::new(id.clone(), vec![content]))
                .block_task();
            tokio::pin!(turn);
            let mut cancel = main.cancelled.clone();
            let mut cancel_sent = false;
            let response = loop {
                tokio::select! {
                    response = &mut turn => break response?,
                    changed = cancel.changed(), if !cancel_sent => {
                        cancel_sent = true;
                        if changed.is_ok() {
                            cx.send_notification(CancelNotification::new(id.clone()))?;
                        }
                    }
                }
            };
            let held = main
                .mapper
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .flush();
            for event in held {
                main.emit(event);
            }
            if let Some(usage) = &response.usage {
                main.emit(update::usage_event(usage));
            }
            Ok(Turn {
                stop: response.stop_reason,
            })
        })
        .await
}

/// Sets the model through the session's model option. An agent that advertises no matching option
/// still runs, on its own default model; the run says so in the log.
async fn apply_model(
    cx: &ConnectionTo<Agent>,
    session: &agent_client_protocol::v1::schema::SessionId,
    advertised: &[SessionConfigOption],
    wanted: &str,
) {
    let Some((config, value)) = model::select(advertised, wanted) else {
        tracing::warn!(
            model = wanted,
            "the ACP agent does not advertise this model; using its default"
        );
        return;
    };
    let request = SetSessionConfigOptionRequest::new(session.clone(), config, value);
    if let Err(error) = cx.send_request(request).block_task().await {
        tracing::warn!(model = wanted, %error, "the ACP agent refused the model; using its default");
    }
}

fn fs_error(error: &fs::FsError) -> agent_client_protocol::Error {
    tracing::warn!(%error, "ACP file request refused");
    agent_client_protocol::Error::invalid_params().data(error.to_string())
}
