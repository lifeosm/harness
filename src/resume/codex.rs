//! Use the account-scoped app-server index, including compressed and paginated history.
use super::catalog::{Kind, Row, valid};
use super::process::Query;
use crate::store;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;

fn rpc(query: &mut Query<'_>, id: u32, method: &str, params: Value) -> Result<Value> {
    query.send(json!({"method":method,"params":params,"id":id}))?;
    while let Some(line) = query.line()? {
        let mut message: Value = serde_json::from_slice(&line)?;
        if message["id"] != id || message.get("method").is_some() {
            continue;
        }
        if message["error"]["code"] == -32603 && method == "thread/list" {
            return Ok(Value::Null);
        }
        ensure!(message.get("result").is_some(), "Account index unavailable");
        return Ok(message["result"].take());
    }
    anyhow::bail!("App server stopped")
}

fn row(v: &Value) -> Option<Row> {
    let id = v["id"].as_str().filter(|id| valid(id))?;
    if v["ephemeral"] == true || v["archived"] == true {
        return None;
    }
    let source = &v["source"];
    // The broad subAgent query includes internal maintenance threads.
    if matches!(source["subAgent"].as_str(), Some("compact" | "memory_consolidation")) {
        return None;
    }
    // Codex 0.180 emits snake_case inside thread_spawn even when the
    // enclosing thread uses camelCase and parentThreadId is null.
    let parent = [
        &v["parentThreadId"],
        &source["subAgent"]["thread_spawn"]["parent_thread_id"],
        &source["subAgent"]["threadSpawn"]["parentThreadId"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .find(|&p| valid(p) && p != id)
    .map(|p| store::key("codex", p));
    let (kind, evidence, blocked) = match source.as_str() {
        _ if !v["parentThreadId"].is_null() || source.get("subAgent").is_some() => {
            (Kind::Agent, "Codex subagent", Some("Nested task · resume its parent"))
        }
        Some("cli") if v["threadSource"].is_null() || v["threadSource"] == "user" => {
            (Kind::Personal, "Interactive CLI · inferred", None)
        }
        Some("cli") => (Kind::Unknown, "Other thread source", None),
        Some("exec") => (Kind::Batch, "Codex exec", None),
        _ => return None,
    };
    Some(Row {
        key: store::key("codex", id),
        cwd: v["cwd"].as_str()?.into(),
        rollout: v["path"].as_str().filter(|s| !s.is_empty()).map(Into::into),
        kind,
        evidence: evidence.into(),
        parent,
        blocked,
        title: ["name", "title"]
            .iter()
            .filter_map(|k| v[*k].as_str())
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .into(),
        preview: v["preview"]
            .as_str()
            .unwrap_or("")
            .trim()
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(96)
            .collect(),
        when: v["updatedAt"].as_i64().unwrap_or_default(),
        model: v["model"].as_str().unwrap_or("").into(),
        ..Row::default()
    })
}

pub fn list(stop: &AtomicBool, mut emit: impl FnMut(Vec<Row>), only: Option<&str>) -> Result<()> {
    let mut query = Query::new("codex", &["app-server", "--stdio"], stop)?;
    let init = rpc(
        &mut query,
        1,
        "initialize",
        json!({"clientInfo":{"name":"harness","version":env!("CARGO_PKG_VERSION")}}),
    )?;
    let version = init["userAgent"]
        .as_str()
        .and_then(|s| s.split_once('/'))
        .and_then(|(_, s)| s.split_whitespace().next())
        .and_then(|s| {
            let mut parts = s.split('.');
            Some((parts.next()?.parse::<u32>().ok()?, parts.next()?.parse::<u32>().ok()?))
        });
    ensure!(
        version.is_some_and(|m| m >= (0, 180)),
        "Account filtering requires Codex 0.180+"
    );
    query.send(json!({"method":"initialized","params":{}}))?;
    let groups = if only.is_some() {
        vec![json!(["cli", "exec", "subAgent"])]
    } else {
        vec![json!(["cli"]), json!(["exec", "subAgent"])]
    };
    let mut id = 1;
    for (n, kinds) in groups.into_iter().enumerate() {
        if n > 0 {
            query.restart_budget();
        }
        let context = if n == 0 {
            "Session list incomplete"
        } else {
            "Agent and batch list incomplete"
        };
        let mut seen = HashSet::new();
        let mut params = json!({"limit":100,"sortKey":"updated_at","archived":false,"modelProviders":[],
            "currentAccountOnly":true,"useStateDbOnly":true,"sourceKinds":kinds});
        if let Some(target) = only {
            params["includedThreadIds"] = json!([target]);
        }
        loop {
            id += 1;
            let reply = rpc(&mut query, id, "thread/list", params.clone()).context(context)?;
            if reply.is_null() {
                // The indexed store returned -32603. Restart once on the default
                // store, keeping the account filter. includedThreadIds forces
                // the indexed store, so apply that restriction locally instead.
                ensure!(
                    params["useStateDbOnly"] == true,
                    "{context} · account index unavailable"
                );
                params["useStateDbOnly"] = json!(false);
                if let Some(fields) = params.as_object_mut() {
                    fields.remove("includedThreadIds");
                    fields.remove("cursor");
                }
                seen.clear();
                continue;
            }
            let rows: Vec<_> = reply["data"]
                .as_array()
                .context("Unexpected thread list")?
                .iter()
                .filter_map(row)
                .filter(|r| only.is_none_or(|target| r.id() == target))
                .collect();
            let matched = only.is_some() && !rows.is_empty();
            emit(rows);
            if matched {
                return Ok(());
            }
            let Some(cursor) = reply["nextCursor"].as_str() else {
                break;
            };
            ensure!(
                seen.len() < 99 && seen.insert(cursor.to_owned()),
                "{context} · pagination limit"
            );
            params["cursor"] = json!(cursor);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_index_links_spawned_threads_without_exposing_them_as_roots() {
        let parent = "11111111-2222-4333-8444-555555555555";
        let id = "22222222-2222-4333-8444-555555555555";
        let mut v = json!({"id":id,"cwd":"/repo","source":"cli","threadSource":"user","name":"Title"});
        let root = row(&v).unwrap();
        assert_eq!((root.kind, root.title.as_str()), (Kind::Personal, "Title"));
        v["threadSource"] = json!("unrecognized");
        assert_eq!(row(&v).unwrap().kind, Kind::Unknown);
        v["parentThreadId"] = json!(null);
        v["source"] = json!({"subAgent":{"thread_spawn":{"parent_thread_id":parent,"depth":1}}});
        let child = row(&v).unwrap();
        assert_eq!(child.parent, Some(store::key("codex", parent)));
        assert_eq!(child.kind, Kind::Agent);
        assert!(child.blocked.is_some());
        v["source"] = json!("cli");
        v["parentThreadId"] = json!(id);
        let bad = row(&v).unwrap();
        assert!(bad.parent.is_none() && bad.blocked.is_some());
        v["archived"] = json!(true);
        assert!(row(&v).is_none());
    }

    #[test]
    fn a_subagent_never_resumes_the_tree_id_and_internal_sources_are_hidden() {
        let parent = "11111111-2222-4333-8444-555555555555";
        let id = "22222222-2222-4333-8444-555555555555";
        let mut v = json!({"sessionId":parent,"id":id,"cwd":"/","source":{"subAgent":{"threadSpawn":{"parentThreadId":parent}}}});
        let r = row(&v).unwrap();
        assert_eq!(r.id(), id);
        assert_eq!(r.parent, Some(store::key("codex", parent)));
        assert!(r.blocked.is_some());
        for source in [
            json!("mcp"),
            json!({"internal":"guardian"}),
            json!("vscode"),
            json!({"subAgent":"compact"}),
            json!({"subAgent":"memory_consolidation"}),
        ] {
            v["source"] = source;
            assert!(row(&v).is_none());
        }
        v["source"] = json!("exec");
        v["preview"] = json!("Review\nsecond line");
        let r = row(&v).unwrap();
        assert_eq!(r.kind, Kind::Batch);
        assert_eq!(r.preview, "Review");
    }
}
