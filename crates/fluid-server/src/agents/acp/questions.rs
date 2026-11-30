//! Questions over ACP (ADR-0044). An agent asks with `elicitation/create` in form mode; the form maps
//! to an `AgentQuestion`, and the dock's answer becomes the accepted form content. The inbox is the
//! way an answer reaches the run waiting under its conversation id.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

use agent_client_protocol::v1::schema::{
    ElicitationAcceptAction, ElicitationContentValue, ElicitationPropertySchema, ElicitationSchema,
    MultiSelectItems, StringPropertySchema,
};
use fluid_core::{
    AgentQuestion, AgentQuestionItem, AgentQuestionOption, AnswerValue, QuestionAnswer,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

static WAITING: LazyLock<Mutex<HashMap<String, UnboundedSender<QuestionAnswer>>>> =
    LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, HashMap<String, UnboundedSender<QuestionAnswer>>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Delivers an answer to the ACP run in flight for `conversation_id`. False when no run is waiting.
pub(crate) fn answer_question(conversation_id: &str, answer: QuestionAnswer) -> bool {
    let sender = waiting().get(conversation_id).cloned();
    sender.is_some_and(|sender| sender.send(answer).is_ok())
}

/// The answers one run receives. Dropping it closes the conversation to answers.
pub(super) struct Inbox {
    key: Option<String>,
    sender: UnboundedSender<QuestionAnswer>,
    pub(super) receiver: UnboundedReceiver<QuestionAnswer>,
}

impl Inbox {
    pub(super) fn open(conversation_id: Option<&str>) -> Self {
        let (sender, receiver) = unbounded_channel();
        let key = conversation_id.map(str::to_string);
        if let Some(key) = &key {
            waiting().insert(key.clone(), sender.clone());
        }
        Self {
            key,
            sender,
            receiver,
        }
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        let Some(key) = &self.key else { return };
        let mut waiting = waiting();
        if waiting
            .get(key)
            .is_some_and(|sender| sender.same_channel(&self.sender))
        {
            waiting.remove(key);
        }
    }
}

/// How an answer to one form field is sent back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldKind {
    Text,
    Integer,
    Number,
    Boolean,
    Many,
}

/// A form turned into a question, with the type of each field so the answer can be typed again.
pub(super) struct Form {
    pub(super) question: AgentQuestion,
    kinds: BTreeMap<String, FieldKind>,
}

pub(super) fn form(id: &str, message: &str, schema: &ElicitationSchema) -> Form {
    let mut items = Vec::new();
    let mut kinds = BTreeMap::new();
    for (key, property) in &schema.properties {
        let (item, kind) = item(key, message, property);
        items.push(item);
        kinds.insert(key.clone(), kind);
    }
    Form {
        question: AgentQuestion {
            id: id.to_string(),
            items,
        },
        kinds,
    }
}

fn item(
    key: &str,
    message: &str,
    property: &ElicitationPropertySchema,
) -> (AgentQuestionItem, FieldKind) {
    let (title, description, options, multiple, custom, kind) = match property {
        ElicitationPropertySchema::String(string) => {
            let options = string_options(string);
            let custom = options.is_empty();
            (
                string.title.clone(),
                string.description.clone(),
                options,
                false,
                custom,
                FieldKind::Text,
            )
        }
        ElicitationPropertySchema::Array(array) => (
            array.title.clone(),
            array.description.clone(),
            multi_options(&array.items),
            true,
            false,
            FieldKind::Many,
        ),
        ElicitationPropertySchema::Boolean(boolean) => (
            boolean.title.clone(),
            boolean.description.clone(),
            vec![option("true", "Yes"), option("false", "No")],
            false,
            false,
            FieldKind::Boolean,
        ),
        ElicitationPropertySchema::Integer(integer) => (
            integer.title.clone(),
            integer.description.clone(),
            Vec::new(),
            false,
            true,
            FieldKind::Integer,
        ),
        ElicitationPropertySchema::Number(number) => (
            number.title.clone(),
            number.description.clone(),
            Vec::new(),
            false,
            true,
            FieldKind::Number,
        ),
        _ => (None, None, Vec::new(), false, true, FieldKind::Text),
    };
    let item = AgentQuestionItem {
        key: key.to_string(),
        header: title.unwrap_or_default(),
        question: description.unwrap_or_else(|| message.to_string()),
        options,
        multiple,
        custom,
    };
    (item, kind)
}

fn option(value: &str, label: &str) -> AgentQuestionOption {
    AgentQuestionOption {
        value: value.into(),
        label: label.into(),
        description: String::new(),
    }
}

fn string_options(string: &StringPropertySchema) -> Vec<AgentQuestionOption> {
    if let Some(one_of) = &string.one_of {
        return one_of
            .iter()
            .map(|choice| AgentQuestionOption {
                value: choice.value.clone(),
                label: choice.title.clone(),
                description: choice.description.clone().unwrap_or_default(),
            })
            .collect();
    }
    string
        .enum_values
        .iter()
        .flatten()
        .map(|value| option(value, value))
        .collect()
}

fn multi_options(items: &MultiSelectItems) -> Vec<AgentQuestionOption> {
    match items {
        MultiSelectItems::String(values) => values
            .values
            .iter()
            .map(|value| option(value, value))
            .collect(),
        MultiSelectItems::Titled(titled) => titled
            .options
            .iter()
            .map(|choice| AgentQuestionOption {
                value: choice.value.clone(),
                label: choice.title.clone(),
                description: choice.description.clone().unwrap_or_default(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The accepted form content for the dock's answer. A value that does not fit its field type falls
/// back to text, so the agent still sees what the user typed.
pub(super) fn accept(form: &Form, answer: &QuestionAnswer) -> ElicitationAcceptAction {
    let content = answer
        .answer
        .iter()
        .map(|(key, value)| {
            let kind = form.kinds.get(key).copied().unwrap_or(FieldKind::Text);
            (key.clone(), typed(kind, value))
        })
        .collect::<BTreeMap<_, _>>();
    ElicitationAcceptAction::new().content(content)
}

fn typed(kind: FieldKind, value: &AnswerValue) -> ElicitationContentValue {
    let first = match value {
        AnswerValue::One(text) => text.clone(),
        AnswerValue::Many(values) => values.join(", "),
    };
    match (kind, value) {
        (FieldKind::Many, AnswerValue::Many(values)) => {
            ElicitationContentValue::StringArray(values.clone())
        }
        (FieldKind::Many, AnswerValue::One(text)) => {
            ElicitationContentValue::StringArray(vec![text.clone()])
        }
        (FieldKind::Boolean, _) => match first.as_str() {
            "true" => ElicitationContentValue::Boolean(true),
            "false" => ElicitationContentValue::Boolean(false),
            _ => ElicitationContentValue::String(first),
        },
        (FieldKind::Integer, _) => first.trim().parse().map_or_else(
            |_| ElicitationContentValue::String(first.clone()),
            ElicitationContentValue::Integer,
        ),
        (FieldKind::Number, _) => first.trim().parse().map_or_else(
            |_| ElicitationContentValue::String(first.clone()),
            ElicitationContentValue::Number,
        ),
        _ => ElicitationContentValue::String(first),
    }
}

#[cfg(test)]
#[path = "questions_tests.rs"]
mod tests;
