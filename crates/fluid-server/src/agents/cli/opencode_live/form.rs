//! Maps the form opencode opens when its `question` tool asks the user something (ADR-0044) onto the
//! agent question contract. Pure: no I/O.

use fluid_core::{AgentQuestion, AgentQuestionItem, AgentQuestionOption};
use serde_json::Value;

use super::events::str_field;

/// The question a `form.created` event opens, with the call that asked it. Only forms the
/// `question` tool opens are questions; any other form is not shown here.
pub(super) fn question_from_form(form: &Value) -> Option<(String, AgentQuestion)> {
    if form.pointer("/metadata/kind").and_then(Value::as_str) != Some("question") {
        return None;
    }
    let call = form.pointer("/metadata/tool/id").and_then(Value::as_str)?;
    let id = str_field(form, "id")?;
    let fields = form.get("fields").and_then(Value::as_array)?;
    let items: Vec<AgentQuestionItem> = fields.iter().filter_map(question_item).collect();
    if items.len() != fields.len() {
        tracing::warn!(%id, "a question asks for a field the dock cannot show");
    }
    Some((call.to_string(), AgentQuestion { id, items }))
}

/// One question item. Only text and multiple-choice fields are questions; other fields are skipped.
fn question_item(field: &Value) -> Option<AgentQuestionItem> {
    let multiple = match field.get("type").and_then(Value::as_str)? {
        "string" => false,
        "multiselect" => true,
        _ => return None,
    };
    let header = str_field(field, "title").unwrap_or_default();
    let question = str_field(field, "description")
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| header.clone());
    let options = field
        .get("options")
        .and_then(Value::as_array)
        .map(|options| options.iter().filter_map(question_option).collect())
        .unwrap_or_default();
    Some(AgentQuestionItem {
        key: str_field(field, "key")?,
        header,
        question,
        options,
        multiple,
        custom: field
            .get("custom")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn question_option(option: &Value) -> Option<AgentQuestionOption> {
    Some(AgentQuestionOption {
        value: str_field(option, "value")?,
        label: str_field(option, "label")?,
        description: str_field(option, "description").unwrap_or_default(),
    })
}
