mod activity;
mod bench;
mod browser;
mod folders;
mod install;
mod mcp;
mod ops;
mod theme;
mod viewer;
use anyhow::{Result, bail, ensure};
use clap::{Arg, ArgAction, ArgMatches, Command};
use serde_json::{Value, json};
use std::io::IsTerminal;
fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
fn flag(k: &'static str) -> Arg {
    Arg::new(k).long(k).action(ArgAction::SetTrue)
}
fn operation(op: &Value) -> Command {
    let n = op["name"].as_str().unwrap();
    let mut c = Command::new(n.split_once('_').map_or(n, |(v, _)| v).to_owned())
        .about(op["description"].as_str().unwrap().to_owned());
    for (k, p) in op["inputSchema"]["properties"].as_object().unwrap() {
        let a = Arg::new(k.clone()).help(p["description"].as_str().unwrap().to_owned());
        let a = match k.as_str() {
            "target" => a.required(
                op["inputSchema"]["required"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("target")),
            ),
            "confirm" => a.long("yes").action(ArgAction::SetTrue),
            "mode" | "ip_family" | "device" | "motion" => a
                .long(k.replace('_', "-"))
                .value_parser(clap::builder::PossibleValuesParser::new(
                    p["enum"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_owned()),
                ))
                .default_value(p["default"].as_str().unwrap().to_owned()),
            _ => a
                .long(k.replace('_', "-"))
                .default_value(p["default"].to_string())
                .value_parser(
                    clap::value_parser!(u64)
                        .range(p["minimum"].as_u64().unwrap()..=p["maximum"].as_u64().unwrap()),
                ),
        };
        c = c.arg(a);
    }
    c
}
fn cli() -> Command {
    let deny = flag("deny-bench").help("Disable network requests");
    let mut c = Command::new("webpnt")
        .bin_name("webpnt")
        .version(concat!(
            env!("CARGO_PKG_VERSION"),
            " (",
            env!("WEBPNT_BUILD"),
            ")"
        ))
        .about("Measure configured pages from this machine")
        .disable_colored_help(true)
        .arg(flag("json").global(true).help("Compact machine output"))
        .arg(Arg::new("target"))
        .subcommand_precedence_over_arg(true)
        .subcommand(
            Command::new("view")
                .about("Inspect a target in the terminal")
                .arg(Arg::new("target").required(true)),
        )
        .subcommand(Command::new("tools").about("List MCP operations"))
        .subcommand(
            Command::new("mcp")
                .about("Serve newline-delimited JSON-RPC on stdio")
                .arg(Arg::new("target"))
                .arg(deny.clone()),
        )
        .subcommand(
            Command::new("install")
                .about("Register Webpnt with an agent host")
                .arg(
                    Arg::new("client")
                        .value_parser(install::TARGETS.to_vec())
                        .required(true),
                )
                .arg(
                    Arg::new("scope")
                        .long("scope")
                        .value_parser(["user", "project"])
                        .default_value("user"),
                )
                .arg(flag("print"))
                .arg(flag("replace"))
                .arg(deny),
        )
        .subcommand(folders::config_cmd())
        .subcommand(
            Command::new("browser")
                .subcommand_required(true)
                .subcommand(
                    Command::new("install")
                        .about("Install pinned browser measurement packages with npm"),
                ),
        );
    let mut journey = Command::new("journey")
        .about("Measure linked page visits with headless Chrome")
        .subcommand_required(true);
    let mut b = Command::new("benchmark")
        .about("Plan or measure one configured page")
        .subcommand_required(true);
    for op in ops::manifest() {
        if op["name"].as_str().unwrap().ends_with("_journey") {
            journey = journey.subcommand(operation(&op))
        } else if op["name"].as_str().unwrap().ends_with("_benchmark") {
            b = b.subcommand(operation(&op))
        } else {
            c = c.subcommand(operation(&op))
        }
    }
    c.subcommand(b).subcommand(journey)
}
fn args(op: &Value, m: &ArgMatches) -> Value {
    let mut a = json!({});
    for k in op["inputSchema"]["properties"].as_object().unwrap().keys() {
        match k.as_str() {
            "confirm" => a[k] = json!(m.get_flag(k)),
            "samples" => a[k] = json!(m.get_one::<u64>(k)),
            _ => {
                if let Some(s) = m.get_one::<String>(k) {
                    a[k] = json!(s)
                }
            }
        }
    }
    a
}
fn text(v: &Value) -> String {
    if let Some(t) = v.get("tools") {
        return t
            .as_array()
            .unwrap()
            .iter()
            .map(|o| {
                format!(
                    "{}  {}",
                    o["name"].as_str().unwrap(),
                    o["description"].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    if v.get("steps").is_some() {
        return browser::text(v);
    }
    if let Some(s) = v.get("summary") {
        return format!(
            "{}  {}  {} passed, {} failed\n                       median        p95\nFirst byte (ms)    {:>10.2} {:>10.2}\nComplete (ms)      {:>10.2} {:>10.2}\nBody (bytes)       {:>10.0} {:>10.0}",
            v["target"].as_str().unwrap(),
            v["mode"].as_str().unwrap(),
            s["successes"],
            s["failures"],
            s["ttfb_ms"]["median"].as_f64().unwrap_or(f64::NAN),
            s["ttfb_ms"]["p95"].as_f64().unwrap_or(f64::NAN),
            s["total_ms"]["median"].as_f64().unwrap_or(f64::NAN),
            s["total_ms"]["p95"].as_f64().unwrap_or(f64::NAN),
            s["body_bytes"]["median"].as_f64().unwrap_or(f64::NAN),
            s["body_bytes"]["p95"].as_f64().unwrap_or(f64::NAN)
        );
    }
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| {
            format!(
                "{k}  {}",
                v.as_str()
                    .map(String::from)
                    .unwrap_or_else(|| v.to_string())
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn run() -> Result<bool> {
    let mut command = cli();
    let m = command.clone().get_matches();
    let j = m.get_flag("json");
    let actor = if std::io::stdin().is_terminal() {
        "cli:terminal"
    } else {
        "cli:script"
    };
    let Some((cmd, s)) = m.subcommand() else {
        if let Some(n) = m.get_one::<String>("target") {
            viewer::view(n)?;
            return Ok(true);
        }
        eprintln!("{}", command.render_usage());
        std::process::exit(2)
    };
    let v = match cmd {
        "browser" => {
            let r = browser::install();
            folders::audit(actor, "browser install", r.is_ok())?;
            r?
        }
        "tools" => json!({"tools":ops::manifest()}),
        "config" => {
            let r = folders::config(s);
            folders::audit(actor, "config", r.is_ok())?;
            r?
        }
        "mcp" => {
            let pin = s.get_one::<String>("target").map(String::as_str);
            ensure!(pin.is_none_or(folders::valid), "invalid target");
            mcp::serve(pin, s.get_flag("deny-bench"))?;
            return Ok(true);
        }
        "view" => {
            viewer::view(s.get_one::<String>("target").unwrap())?;
            return Ok(true);
        }
        "install" => {
            let scope = if s.get_one::<String>("scope").unwrap() == "user" {
                install::Scope::User
            } else {
                install::Scope::Project
            };
            let r = install::install(
                s.get_one::<String>("client").unwrap(),
                scope,
                &install::Launch {
                    deny_bench: s.get_flag("deny-bench"),
                },
                s.get_flag("print"),
                s.get_flag("replace"),
                &std::env::current_dir()?,
            );
            folders::audit(actor, "install", r.is_ok())?;
            let report = r?;
            if j {
                println!("{}", report.json())
            } else {
                println!("{}", report.plain())
            }
            if report.refused()
                && let Some(s) = report.said
            {
                bail!("{s}")
            }
            return Ok(!report.refused());
        }
        _ => {
            let (name, sub) = if matches!(cmd, "benchmark" | "journey") {
                let (verb, a) = s.subcommand().unwrap();
                (format!("{verb}_{cmd}"), a)
            } else {
                (cmd.to_owned(), s)
            };
            let Some(op) = ops::manifest().into_iter().find(|o| o["name"] == name) else {
                bail!("unknown operation")
            };
            ops::execute(&op, args(&op, sub), actor, None, false)?
        }
    };
    if j {
        println!("{v}")
    } else {
        println!("{}", text(&v))
    }
    Ok(v["summary"]["failures"].as_u64().unwrap_or_default() == 0)
}
fn main() {
    match run() {
        Ok(true) => (),
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("webpnt: {}", e.to_string().replace(['\n', '\r'], " "));
            std::process::exit(1)
        }
    }
}
