//! The structural rules CAT's reader checks, applied to a dataset's JSON: every index inside its
//! list, flat lists in whole groups, every required root field present.

use serde_json::Value;

const REQUIRED: [&str; 20] = [
    "v",
    "t0",
    "kinds",
    "projects",
    "sessions",
    "prompts",
    "tools",
    "details",
    "calls",
    "failClasses",
    "fails",
    "failPats",
    "failMsgs",
    "repos",
    "repoProjects",
    "commitUrls",
    "commits",
    "prs",
    "releases",
    "plugins",
];

fn list<'a>(data: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    data.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{key} is missing or not a list"))
}

fn int(value: &Value, what: &str) -> Result<i64, String> {
    value
        .as_i64()
        .ok_or_else(|| format!("{what} is not an integer: {value}"))
}

/// `value` is -1 (when `allow_none`) or an index below `len`.
fn within(value: &Value, len: usize, allow_none: bool, what: &str) -> Result<(), String> {
    let number = int(value, what)?;
    let low = if allow_none { -1 } else { 0 };
    if number < low || number >= len as i64 {
        return Err(format!("{what} = {number} is outside 0..{len}"));
    }
    Ok(())
}

/// A request row has `width` items, the cost (index 7) being null or a number.
fn row_shape(row: &Value, width: usize, what: &str) -> Result<(), String> {
    if row.as_array().map(Vec::len) != Some(width) {
        return Err(format!("a {what} row does not hold {width} items"));
    }
    if !(row[7].is_null() || row[7].is_number()) {
        return Err(format!("a {what} cost is neither null nor a number"));
    }
    Ok(())
}

pub(super) fn check(data: &Value) -> Result<(), String> {
    for key in REQUIRED {
        if data.get(key).is_none() {
            return Err(format!("required field {key} is missing"));
        }
    }
    if data["v"] != 2 {
        return Err("v is not 2".into());
    }
    let sessions = list(data, "sessions")?.len();
    let prompts = list(data, "prompts")?.len();
    let tools = list(data, "tools")?.len();
    let detail_list = list(data, "details")?;
    let details = detail_list.len();
    let kinds = list(data, "kinds")?.len();
    let agents = list(data, "agents")?.len();
    let calls = list(data, "calls")?;
    let fails = list(data, "fails")?;
    if calls.len() % 8 != 0 || fails.len() % 4 != 0 {
        return Err("a flat list is not a whole number of groups".into());
    }
    if detail_list.first().and_then(Value::as_str) != Some("") {
        return Err("details[0] is not empty".into());
    }
    let count = calls.len() / 8;
    if list(data, "callAgents")?.len() != count {
        return Err("callAgents does not hold one entry per call".into());
    }
    let mut previous = 0;
    for group in calls.chunks(8) {
        let start = int(&group[0], "call start")?;
        if !(previous..=i64::from(i32::MAX)).contains(&start) {
            return Err(format!("call start {start} is out of order or range"));
        }
        previous = start;
        if int(&group[1], "duration")? < 0 || !(0..=15).contains(&int(&group[4], "flags")?) {
            return Err("a duration or flags value is out of range".into());
        }
        within(&group[2], kinds, false, "call kind")?;
        within(&group[3], sessions, false, "call session")?;
        within(&group[5], tools, false, "call tool")?;
        within(&group[6], details, false, "call detail")?;
        within(&group[7], prompts, true, "call prompt")?;
    }
    for owner in list(data, "callAgents")? {
        within(owner, agents + 1, false, "callAgents entry")?;
    }
    let classes = list(data, "failClasses")?.len();
    let pats = list(data, "failPats")?.len();
    let msgs = list(data, "failMsgs")?.len();
    for group in fails.chunks(4) {
        within(&group[0], count, false, "fail call")?;
        let failed = int(&group[0], "fail call")?;
        let flags = usize::try_from(failed)
            .ok()
            .and_then(|call| calls.get(call * 8 + 4))
            .map(|flags| int(flags, "flags"))
            .transpose()?
            .unwrap_or(0);
        if flags & 2 == 0 {
            return Err(format!("fail call {failed} does not carry flag 2"));
        }
        within(&group[1], classes, false, "fail class")?;
        within(&group[2], pats, false, "fail pattern")?;
        within(&group[3], msgs, false, "fail message")?;
    }
    for prompt in list(data, "prompts")? {
        within(&prompt["s"], sessions, false, "prompt session")?;
        if prompt["tk"].as_array().map(Vec::len) != Some(6) {
            return Err("prompt tk does not hold 6 figures".into());
        }
        if int(&prompt["e"], "prompt end")? < int(&prompt["t"], "prompt start")? {
            return Err("a prompt ends before it starts".into());
        }
    }
    for session in list(data, "sessions")? {
        within(
            &session["p"],
            list(data, "projects")?.len(),
            false,
            "session project",
        )?;
    }
    for agent in list(data, "agents")? {
        if agent.as_array().map(Vec::len) != Some(3) {
            return Err("an agent row does not hold 3 items".into());
        }
        within(&agent[0], sessions, false, "agent session")?;
        within(&agent[1], count, true, "agent call")?;
    }
    for row in list(data, "requests")? {
        row_shape(row, 8, "request")?;
        within(&row[1], sessions, false, "request session")?;
        within(&row[2], prompts, true, "request prompt")?;
    }
    for row in list(data, "agentRequests")? {
        row_shape(row, 9, "agent request")?;
        within(&row[1], agents, false, "agent request agent")?;
        within(&row[8], prompts, true, "agent request turn")?;
    }
    Ok(())
}
