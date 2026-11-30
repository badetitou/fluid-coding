//! `elicitation/create` (ADR-0044): shows a form question in the dock and answers the agent with what
//! the user sends back, or with a cancel when the run is stopped.

use std::sync::atomic::Ordering;

use agent_client_protocol::v1::{
    Responder,
    schema::{
        CreateElicitationRequest, CreateElicitationResponse, ElicitationAction, ElicitationMode,
        ElicitationScope,
    },
};
use fluid_core::AgentEvent;

use super::{client::Shared, questions};

/// A form fluid cannot show (URL mode, unknown modes) is declined, not left hanging.
pub(super) async fn ask(
    shared: Shared,
    request: CreateElicitationRequest,
    responder: Responder<CreateElicitationResponse>,
) -> Result<(), agent_client_protocol::Error> {
    let ElicitationMode::Form(form_mode) = &request.mode else {
        return responder.respond(CreateElicitationResponse::new(ElicitationAction::Decline));
    };
    let tool = match &form_mode.scope {
        ElicitationScope::Session(scope) => scope.tool_call_id.as_ref().map(ToString::to_string),
        _ => None,
    }
    .unwrap_or_else(|| "elicitation".to_string());
    let id = format!(
        "elicitation-{}",
        shared.next_question.fetch_add(1, Ordering::SeqCst)
    );
    let form = questions::form(&id, &request.message, &form_mode.requested_schema);
    shared.emit(AgentEvent::Question {
        tool,
        question: form.question.clone(),
    });
    let mut cancelled = shared.cancelled.clone();
    let mut inbox = shared.inbox.lock().await;
    let action = loop {
        tokio::select! {
            answer = inbox.receiver.recv() => match answer {
                Some(answer) if answer.question_id == id => {
                    break ElicitationAction::Accept(questions::accept(&form, &answer));
                }
                Some(_) => {}
                None => break ElicitationAction::Cancel,
            },
            _ = cancelled.changed() => break ElicitationAction::Cancel,
        }
    };
    responder.respond(CreateElicitationResponse::new(action))
}
