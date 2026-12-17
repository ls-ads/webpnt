use crate::folders::{self, Target};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};
const LOCK: &str = include_str!("../browser/package-lock.json");
const MANIFEST: &str = include_str!("../browser/package.json");
const RUNNER: &str = include_str!("../browser/journey.cjs");
fn dir() -> Result<PathBuf> {
    Ok(folders::home()?.join("browser"))
}

pub fn installed() -> bool {
    let Ok(p) = dir() else { return false };
    fs::read_to_string(p.join("package-lock.json")).is_ok_and(|s| s == LOCK)
        && ["playwright-core", "web-vitals"].iter().all(|name| {
            p.join("node_modules")
                .join(name)
                .join("package.json")
                .is_file()
        })
}

pub fn install() -> Result<Value> {
    let p = dir()?;
    fs::create_dir_all(&p)?;
    fs::write(p.join("package.json"), MANIFEST)?;
    fs::write(p.join("package-lock.json"), LOCK)?;
    let o = Command::new(if cfg!(windows) { "npm.cmd" } else { "npm" })
        .current_dir(&p)
        .args(["ci", "--ignore-scripts", "--no-audit", "--no-fund"])
        .output()
        .context("install Node.js 22+ and npm")?;
    ensure!(
        o.status.success() && installed(),
        "npm ci failed ({}), check npm connectivity and permissions",
        o.status
    );
    Ok(json!({"browser_installed":true,"requires":"Google Chrome"}))
}

pub fn journey(
    alias: &str,
    t: &Target,
    device: &str,
    motion: &str,
    run: bool,
    confirmed: bool,
    (deny, actor): (bool, &str),
) -> Result<Value> {
    let links = t.steps()?;
    let mut v = json!({"target":alias,"device":device,"motion":motion,"pages":links.len()+1,"browser_installed":installed(),"timeout_s":120});
    if !run {
        return Ok(v);
    }
    ensure!(!deny, "browser requests disabled by --deny-bench");
    ensure!(confirmed, "confirm navigation with --yes or confirm=true");
    ensure!(
        installed(),
        "run webpnt browser install with Node.js 22+ and install Chrome"
    );
    let live = crate::activity::Run::start(alias, actor, "Browser pages", links.len() + 1)?;
    let mut child = Command::new("node")
        .current_dir(dir()?)
        .args(["--input-type=commonjs", "-e", RUNNER])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("install Node.js 22+")?;
    let input = json!({"activity":live.dir,"url":t.url,"host":t.host,"links":links,"device":device,"motion":motion});
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())?;
    let o = child.wait_with_output()?;
    ensure!(
        o.status.success(),
        "browser worker stopped ({}), check Chrome and Node.js",
        o.status
    );
    let result: Value = serde_json::from_slice(&o.stdout).context("invalid browser result")?;
    ensure!(
        result["steps"].is_array(),
        "could not start Chrome, check the browser installation"
    );
    live.finish(result["summary"]["failures"].as_u64().unwrap_or(0))?;
    v.as_object_mut()
        .unwrap()
        .extend(result.as_object().unwrap().clone());
    Ok(v)
}
pub fn text(v: &Value) -> String {
    let mut lines = vec![
        format!(
            "{}   {}   milliseconds except CLS",
            v["target"].as_str().unwrap(),
            v["device"].as_str().unwrap()
        ),
        "Step      FCP      LCP      INP       CLS     Load   Status".into(),
    ];
    for row in v["steps"].as_array().unwrap() {
        let metric = |key: &str| {
            row[key]
                .as_f64()
                .map(|x| {
                    if key == "cls" {
                        format!("{x:.4}")
                    } else {
                        format!("{x:.0}")
                    }
                })
                .unwrap_or_else(|| "-".into())
        };
        lines.push(format!(
            "{:>4} {:>8} {:>8} {:>8} {:>9} {:>8}   {}",
            row["step"].as_u64().unwrap(),
            metric("fcp_ms"),
            metric("lcp_ms"),
            metric("inp_ms"),
            metric("cls"),
            metric("load_ms"),
            row["reason"]
                .as_str()
                .or_else(|| row["status"].as_str())
                .unwrap_or("-")
        ));
    }
    lines.join("\n")
}
