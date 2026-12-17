use crate::{bench, folders};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

pub const INSTRUCTIONS: &str = "Webpnt measures developer-configured pages. Call status first, then plan_benchmark before run_benchmark. Use only target aliases. No page text or setup changes. Use only trusted read-only flows. For browser steps use plan_journey then run_journey. Each run needs confirm=true.";
pub fn manifest() -> Vec<Value> {
    [
        "status",
        "check",
        "plan_benchmark",
        "run_benchmark",
        "plan_journey",
        "run_journey",
    ]
    .into_iter()
    .map(describe)
    .collect()
}

fn describe(name: &str) -> Value {
    let run = name.starts_with("run_");
    let mut props = json!({
        "target": {"type":"string", "minLength":1, "maxLength":64,
            "pattern":"^[a-zA-Z0-9_-]+$", "description":"Configured page alias"}
    });
    let mut required = vec![];
    if name.ends_with("_benchmark") {
        required.push("target");
        props["samples"] = json!({"type":"integer","minimum":1,"maximum":30,"default":5,"description":"Timed GETs"});
        props["mode"] = json!({"type":"string","enum":["fresh","reuse"],"default":"fresh","description":"New processes or one primed connection"});
        props["ip_family"] = json!({"type":"string","enum":["auto","ipv4","ipv6"],"default":"auto","description":"Network address selection"});
    }
    if name.ends_with("_journey") {
        required.push("target");
        props["motion"] = json!({"type":"string","enum":["no-preference","reduce"],"default":"no-preference","description":"Browser motion preference"});
        props["device"] = json!({"type":"string","enum":["desktop","mobile"],"default":"desktop","description":"Desktop or emulated touch layout"});
    }
    if run {
        props["confirm"] = json!({"type":"boolean","description":"Confirm sending these requests"});
        required.push("confirm");
    }
    let description = match name {
        "status" => "List configured page aliases locally",
        "plan_journey" => "Preview an operator-defined browser journey locally",
        "run_journey" => "Measure linked page renders and lab Web Vitals in isolated Chrome",
        "check" => "Check local configuration and curl without sending requests",
        "plan_benchmark" => "Preview request count and transfer bounds locally",
        _ => "Time sequential HTTP GETs and return metrics without content",
    };
    json!({
        "name":name,"description":description,
        "inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":run}
    })
}
pub fn validate(op: &Value, a: &Value) -> Result<()> {
    let schema = &op["inputSchema"];
    let props = schema["properties"].as_object().unwrap();
    for k in schema["required"].as_array().unwrap() {
        ensure!(a.get(k.as_str().unwrap()).is_some(), "missing {k}");
    }
    for (k, v) in a.as_object().context("arguments must be an object")? {
        let Some(s) = props.get(k) else {
            bail!(
                "unknown parameter, expected {}",
                props.keys().cloned().collect::<Vec<_>>().join(", ")
            )
        };
        match s["type"].as_str().unwrap() {
            "boolean" => ensure!(v.is_boolean(), "{k} must be boolean"),
            "integer" => ensure!(
                v.as_u64()
                    .is_some_and(|x| x >= s["minimum"].as_u64().unwrap()
                        && x <= s["maximum"].as_u64().unwrap()),
                "{k} must be {} to {}",
                s["minimum"],
                s["maximum"]
            ),
            _ if k == "target" => ensure!(
                v.as_str().is_some_and(folders::valid),
                "expected a configured target alias"
            ),
            _ => ensure!(
                s["enum"].as_array().unwrap().contains(v),
                "{k} must be {}",
                s["enum"]
            ),
        }
    }
    Ok(())
}
pub fn execute(
    op: &Value,
    mut a: Value,
    actor: &str,
    pin: Option<&str>,
    deny: bool,
) -> Result<Value> {
    let name = op["name"].as_str().unwrap();
    let r = (|| {
        if let Some(p) = pin {
            ensure!(
                a.get("target").is_none_or(|v| v == p),
                "server pinned to a different target"
            );
            if a.is_object() {
                a["target"] = json!(p)
            }
        }
        validate(op, &a)?;
        let ts = folders::targets()
            .map_err(|_| anyhow::anyhow!("invalid local configuration, run webpnt config check"))?;
        let target = a["target"].as_str();
        let page = target
            .map(|n| {
                ts.get(n)
                    .context("unknown target, run webpnt config set NAME --url URL")
            })
            .transpose()?;
        if name == "status" || name == "check" {
            let names: Vec<_> = ts
                .keys()
                .filter(|n| target.is_none_or(|t| *n == t))
                .collect();
            let mut v = json!({"count":names.len(),"bench_enabled":!deny,"browser_installed":crate::browser::installed()});
            let journeys: Vec<_> = names
                .iter()
                .filter(|n| !ts[**n].journey.is_empty())
                .collect();
            if !journeys.is_empty() {
                v["journeys"] = json!(journeys);
            }
            if !names.is_empty() {
                v["targets"] = json!(names);
            }
            if name == "check" {
                ensure!(
                    !ts.is_empty(),
                    "no targets, run webpnt config set NAME --url URL"
                );
                v["curl"] = json!(bench::version()?);
                v["valid"] = json!(true)
            }
            return Ok(v);
        }
        let props = &op["inputSchema"]["properties"];
        if name.ends_with("_journey") {
            let device = a["device"]
                .as_str()
                .unwrap_or_else(|| props["device"]["default"].as_str().unwrap());
            let motion = a["motion"]
                .as_str()
                .unwrap_or_else(|| props["motion"]["default"].as_str().unwrap());
            return crate::browser::journey(
                target.unwrap(),
                page.unwrap(),
                device,
                motion,
                name == "run_journey",
                a["confirm"] == true,
                (deny, actor),
            );
        }
        let n = a["samples"]
            .as_u64()
            .unwrap_or_else(|| props["samples"]["default"].as_u64().unwrap())
            as usize;
        let mode = a["mode"]
            .as_str()
            .unwrap_or_else(|| props["mode"]["default"].as_str().unwrap());
        let family = a["ip_family"]
            .as_str()
            .unwrap_or_else(|| props["ip_family"]["default"].as_str().unwrap());
        let warm = mode == "reuse";
        let mut v = json!({"target":target,"mode":mode,"ip_family":family,"requests":n+usize::from(warm),"timed":n,"timeout_s":8,"max_body_bytes":8388608,"protocol":"http/1.1"});
        if name == "run_benchmark" {
            ensure!(
                !deny,
                "benchmark disabled, the person must start webpnt mcp without --deny-bench"
            );
            ensure!(
                a["confirm"] == true,
                "confirm requests with --yes or confirm=true"
            );
            let live = crate::activity::Run::start(
                target.unwrap(),
                actor,
                if warm {
                    "HTTP requests (one batch)"
                } else {
                    "HTTP samples"
                },
                n + usize::from(warm),
            )?;
            let metrics = bench::run(page.unwrap(), n, warm, family, &live)?;
            live.finish(metrics["summary"]["failures"].as_u64().unwrap_or(0))?;
            v.as_object_mut()
                .unwrap()
                .extend(metrics.as_object().unwrap().clone());
        }
        Ok(v)
    })();
    folders::audit(
        actor,
        name,
        r.as_ref()
            .is_ok_and(|v| v["summary"]["failures"].as_u64().unwrap_or(0) == 0),
    )
    .map_err(|_| anyhow::anyhow!("cannot record local audit event"))?;
    r
}
