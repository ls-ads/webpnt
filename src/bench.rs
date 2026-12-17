#[path = "quantiles.rs"]
mod quantiles;
use crate::folders::Target;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::process::{Command, Stdio};

const FORMAT: &str = r#"%{exitcode} %{response_code} %{num_connects} %{time_namelookup} %{time_connect} %{time_appconnect} %{time_starttransfer} %{time_total} %{size_download}\n"#;

pub fn curl() -> Result<Command> {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    c.args([
        "-q",
        "--silent",
        "--globoff",
        "--noproxy",
        "*",
        "--proto",
        "=http,https",
        "--http1.1",
        "--compressed",
        "--max-time",
        "8",
        "--max-filesize",
        "8388608",
        "--user-agent",
        concat!("webpnt/", env!("CARGO_PKG_VERSION")),
    ])
    .stdin(Stdio::null())
    .stderr(Stdio::null());
    Ok(c)
}
pub fn version() -> Result<String> {
    let o = curl()?
        .arg("--version")
        .output()
        .context("install curl 8.4 or later")?;
    let s = String::from_utf8(o.stdout)?;
    let v = s
        .split_whitespace()
        .nth(1)
        .context("cannot identify curl")?;
    let mut parts = v.split('.').take(2).map(|x| x.parse::<u32>().unwrap_or(0));
    ensure!(
        (parts.next(), parts.next()) >= (Some(8), Some(4)),
        "install curl 8.4 or later"
    );
    Ok(v.into())
}
fn transfer(t: &Target, n: usize, family: &str) -> Result<Vec<Value>> {
    let mut c = curl()?;
    match family {
        "ipv4" => {
            c.arg("-4");
        }
        "ipv6" => {
            c.arg("-6");
        }
        _ => {}
    }
    if !t.host.is_empty() {
        c.args(["-H", &format!("Host: {}", t.host)]);
    }
    c.args(["--write-out", FORMAT]);
    for _ in 0..n {
        c.args([
            "-o",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
            "--url",
            &t.url,
        ]);
    }
    let o = c.output().context("cannot start curl")?;
    let s = String::from_utf8(o.stdout)?;
    let rows = s.lines().map(parse).collect::<Result<Vec<_>>>()?;
    ensure!(rows.len() == n, "curl returned incomplete timing data");
    Ok(rows)
}
fn parse(line: &str) -> Result<Value> {
    let v: Vec<f64> = line
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    ensure!(v.len() == 9, "unexpected curl metrics");
    let ms = |i: usize| (v[i] * 1_000_000.).round() / 1000.;
    let ok = v[0] == 0. && v[1] == 200.;
    Ok(
        json!({"status":if ok{"ok"}else{"failed"},"curl_exit":v[0] as u32,"http_status":v[1] as u32,"new_connections":v[2] as u32,"dns_ms":ms(3),"connect_ms":ms(4),"tls_ms":ms(5),"ttfb_ms":ms(6),"total_ms":ms(7),"body_bytes":v[8] as u64}),
    )
}
pub fn stats(rows: &[Value]) -> Value {
    let good: Vec<_> = rows.iter().filter(|r| r["status"] == "ok").collect();
    let mut out = json!({"successes":good.len(),"failures":rows.len()-good.len(),"reused":good.iter().filter(|r|r["new_connections"]==0).count()});
    if !good.is_empty() {
        for k in ["ttfb_ms", "total_ms", "body_bytes"] {
            let mut a: Vec<_> = good.iter().map(|r| r[k].as_f64().unwrap()).collect();
            let [min, median, p95, max] = quantiles::distribution(&mut a);
            out[k] = json!({"min":min,"median":median,"p95":p95,"max":max});
        }
    }
    out
}
pub fn run(
    t: &Target,
    n: usize,
    warm: bool,
    family: &str,
    live: &crate::activity::Run,
) -> Result<Value> {
    let engine = version()?;
    let mut rows = vec![];
    let mut out = json!({"curl":engine,"started_at":crate::now()});
    if warm {
        live.step(1)?;
        rows = transfer(t, n + 1, family)?;
        out["warmup"] = rows.remove(0);
        for r in &mut rows {
            if r["new_connections"] != 0 && r["status"] == "ok" {
                r["status"] = json!("failed");
                r["reason"] = json!("reconnected");
            }
        }
    } else {
        for i in 0..n {
            live.step(i + 1)?;
            rows.extend(transfer(t, 1, family)?);
        }
    }
    out["summary"] = stats(&rows);
    out["samples"] = json!(rows);
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failures_excluded() {
        let a = parse("0 200 1 0 0 0 0.021 0.032 455").unwrap();
        let b = parse("0 404 1 0 0 0 0.001 0.001 1").unwrap();
        let c = parse("28 200 1 0 0 0 0.021 8 42").unwrap();
        let s = stats(&[a, b, c]);
        assert_eq!(s["failures"], 2);
        assert_eq!(s["total_ms"]["p95"], 32.);
    }
    #[test]
    fn distribution() {
        let rows = (1..=20)
            .map(|i| json!({"status":"ok","body_bytes":5,"total_ms":i,"ttfb_ms":i}))
            .collect::<Vec<_>>();
        let s = stats(&rows);
        assert_eq!(s["total_ms"]["median"], 10.5);
        assert_eq!(s["ttfb_ms"]["p95"], 19.);
    }
}
