use crate::ops;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const INFO: &str = "io.modelcontextprotocol/clientInfo";
fn actor(v: &Value) -> String {
    let s = v["name"].as_str().unwrap_or("unknown");
    format!(
        "mcp:{}",
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c))
            .take(50)
            .collect::<String>()
    )
}
fn respond(
    req: &Value,
    who: &mut String,
    pin: Option<&str>,
    deny: bool,
) -> Result<Value, (i32, String)> {
    let p = &req["params"];
    let method = req["method"]
        .as_str()
        .ok_or((-32600, "invalid request".into()))?;
    if req["jsonrpc"] != "2.0" {
        return Err((-32600, "invalid request".into()));
    }
    let version = &p["_meta"][VERSION];
    let modern = method == "server/discover" || !version.is_null();
    if !version.is_null() && version != "2026-07-28" {
        return Err((-32022, "unsupported protocol".into()));
    }
    let server = json!({"name":"webpnt","version":env!("CARGO_PKG_VERSION")});
    let instructions = format!(
        "{} Benchmarking {}.",
        ops::INSTRUCTIONS,
        if deny {
            "disabled by --deny-bench"
        } else {
            "enabled"
        }
    );
    let mut result = match method {
        "initialize" => {
            *who = actor(&p["clientInfo"]);
            let v = p["protocolVersion"]
                .as_str()
                .filter(|v| {
                    matches!(
                        *v,
                        "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25"
                    )
                })
                .unwrap_or("2025-11-25");
            json!({"protocolVersion":v,"serverInfo":server,"capabilities":{"tools":{}},"instructions":instructions})
        }
        "server/discover" => {
            json!({"supportedVersions":["2026-07-28"],"capabilities":{"tools":{}},"instructions":instructions,"ttlMs":3600000,"cacheScope":"private"})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":ops::manifest()}),
        "tools/call" => {
            let name = p["name"]
                .as_str()
                .ok_or((-32602, "missing tool name".into()))?;
            let op = ops::manifest()
                .into_iter()
                .find(|v| v["name"] == name)
                .ok_or_else(|| (-32602, format!("there is no tool '{name}'")))?;
            let a = p.get("arguments").cloned().unwrap_or(json!({}));
            let client = if modern {
                actor(&p["_meta"][INFO])
            } else {
                who.clone()
            };
            let (fail, s) = match ops::execute(&op, a, &client, pin, deny) {
                Ok(v) => (false, v.to_string()),
                Err(e) => (true, format!("webpnt: {e}")),
            };
            json!({"isError":fail,"content":[{"type":"text","text":s}]})
        }
        _ => return Err((-32601, "unknown method".into())),
    };
    if modern {
        result["resultType"] = json!("complete");
        result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":server});
        if method == "tools/list" {
            result["ttlMs"] = json!(3600000);
            result["cacheScope"] = json!("private");
        }
    }
    Ok(result)
}
pub fn serve(pin: Option<&str>, deny: bool) -> anyhow::Result<()> {
    let mut who = String::from("mcp");
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let l = line?;
        let mut reply = json!({"jsonrpc":"2.0","id":null});
        match serde_json::from_str::<Value>(&l) {
            Ok(r) => {
                if r.get("id").is_none() && r.get("method").is_some() {
                    continue;
                }
                reply["id"] = r["id"].clone();
                match respond(&r, &mut who, pin, deny) {
                    Ok(v) => reply["result"] = v,
                    Err((code, message)) => reply["error"] = json!({"code":code,"message":message}),
                }
            }
            Err(_) => reply["error"] = json!({"code":-32700,"message":"parse error"}),
        }
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}
