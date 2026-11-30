use agent_client_protocol::v1::schema::SessionConfigSelectOption;

use super::*;

fn model_option() -> SessionConfigOption {
    SessionConfigOption::select(
        "model",
        "Model",
        "sonnet",
        vec![
            SessionConfigSelectOption::new("sonnet", "Claude Sonnet"),
            SessionConfigSelectOption::new("anthropic/opus", "Claude Opus"),
        ],
    )
    .category(SessionConfigOptionCategory::Model)
}

#[test]
fn a_model_is_found_by_id_or_by_name() {
    let options = [model_option()];
    let (config, value) = select(&options, "anthropic/opus").expect("by id");
    assert_eq!((&*config.0, &*value.0), ("model", "anthropic/opus"));
    let (_, value) = select(&options, " claude sonnet ").expect("by name");
    assert_eq!(&*value.0, "sonnet");
}

#[test]
fn an_unadvertised_model_selects_nothing() {
    assert!(select(&[model_option()], "gpt-9").is_none());
    assert!(select(&[], "sonnet").is_none());
}

#[test]
fn only_an_option_in_the_model_category_counts() {
    let mode = SessionConfigOption::select(
        "mode",
        "Mode",
        "sonnet",
        vec![SessionConfigSelectOption::new("sonnet", "Sonnet")],
    )
    .category(SessionConfigOptionCategory::Mode);
    assert!(select(&[mode], "sonnet").is_none());
}
