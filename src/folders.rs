use anyhow::{Context, Result, bail, ensure};
use clap::{Arg, ArgAction, ArgMatches, Command};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{IsTerminal, Write},
    path::PathBuf,
};

pub fn config_dir() -> Option<PathBuf> {
    if let Some(p) = env::var_os("WEBPNT_HOME") {
        return Some(p.into());
    }
    let base = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|p| p.join("webpnt"))
}
pub fn home() -> Result<PathBuf> {
    config_dir().context("cannot find config directory")
}
#[derive(Default, Debug)]
pub struct Target {
    pub url: String,
    pub host: String,
    pub journey: String,
}
pub type Targets = BTreeMap<String, Target>;
pub fn valid(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
impl Target {
    pub fn steps(&self) -> Result<Vec<&str>> {
        ensure!(
            !self.journey.is_empty(),
            "configure a browser journey with webpnt config set NAME --journey /next/,/"
        );
        let paths: Vec<_> = self.journey.split(',').collect();
        ensure!(
            paths.len() <= 9
                && paths.iter().all(|p| p.len() <= 512
                    && p.starts_with('/')
                    && !p.contains("//")
                    && !p.split('/').any(|s| matches!(s, "." | ".."))
                    && p.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"/-._~".contains(&c))),
            "use 1 to 9 comma-separated absolute paths without queries or fragments"
        );
        Ok(paths)
    }
    fn check(&self) -> Result<()> {
        let u = url::Url::parse(&self.url).map_err(|_| anyhow::anyhow!("invalid URL"))?;
        ensure!(
            matches!(u.scheme(), "http" | "https")
                && u.host().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
                && !self.url.contains(['@', '\\'])
                && !self.url.contains(char::is_whitespace)
                && !self.url.contains(char::is_control),
            "use an HTTP(S) URL without credentials, query, whitespace or fragment"
        );
        if !self.journey.is_empty() {
            self.steps()?;
        }
        if !self.host.is_empty() {
            ensure!(
                u.scheme() == "http"
                    && matches!(u.host_str(), Some("127.0.0.1" | "[::1]"))
                    && self.host.len() <= 253
                    && self.host.split('.').all(|label| !label.is_empty()
                        && label.len() <= 63
                        && label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')),
                "host override needs a loopback HTTP URL and a DNS name"
            );
        }
        Ok(())
    }
}
fn parse(s: &str) -> Result<Targets> {
    let mut all = Targets::new();
    let mut cur = None;
    for l in s
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with(['#', ';']))
    {
        if let Some(n) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            ensure!(
                valid(n) && !all.contains_key(n),
                "invalid or duplicate target name"
            );
            cur = Some(all.entry(n.into()).or_default());
            continue;
        }
        let t = cur.as_deref_mut().context("expected [target]")?;
        let (k, v) = l.split_once('=').context("expected key=value")?;
        let f = match k.trim() {
            "url" => &mut t.url,
            "host" => &mut t.host,
            "journey" => &mut t.journey,
            _ => bail!("expected url, host or journey"),
        };
        ensure!(
            f.is_empty() && !v.trim().is_empty(),
            "duplicate or empty setting"
        );
        *f = v.trim().into();
    }
    ensure!(all.len() <= 64, "at most 64 targets");
    for t in all.values() {
        t.check()?;
    }
    Ok(all)
}
fn read() -> Result<String> {
    match fs::read_to_string(home()?.join("targets.ini")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        r => Ok(r?),
    }
}
pub fn targets() -> Result<Targets> {
    parse(&read()?)
}
fn save(before: &str, s: &str) -> Result<()> {
    parse(s)?;
    let dir = home()?;
    fs::create_dir_all(&dir)?;
    let mut f = tempfile::NamedTempFile::new_in(&dir)?;
    f.write_all(s.as_bytes())?;
    ensure!(read()? == before, "configuration changed, retry");
    f.persist(dir.join("targets.ini"))?;
    Ok(())
}
pub fn config_cmd() -> Command {
    Command::new("config")
        .about("Manage named pages on this computer")
        .subcommand_required(true)
        .subcommands(["list", "path", "edit"].map(Command::new))
        .subcommand(Command::new("show").arg(Arg::new("name").required(true)))
        .subcommand(Command::new("check").arg(Arg::new("name")))
        .subcommand(
            Command::new("remove")
                .arg(Arg::new("name").required(true))
                .arg(Arg::new("yes").long("yes").action(ArgAction::SetTrue)),
        )
        .subcommand(
            Command::new("set")
                .arg(Arg::new("name").required(true))
                .arg(Arg::new("url").long("url")).arg(Arg::new("journey").long("journey").help("Opt in to browser navigation through comma-separated link paths, empty to clear"))
                .arg(
                    Arg::new("host")
                        .long("host")
                        .help("Virtual host on a local HTTP forward, empty to clear"),
                ),
        )
}
fn ask(q: &str) -> Result<String> {
    ensure!(std::io::stdin().is_terminal(), "supply flags in scripts");
    eprint!("{q} ");
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    Ok(s.trim().into())
}
pub fn config(m: &ArgMatches) -> Result<Value> {
    let (cmd, a) = m.subcommand().unwrap();
    let p = home()?.join("targets.ini");
    if cmd == "path" {
        return Ok(json!({"path":p}));
    }
    let before = read()?;
    if cmd == "edit" {
        let mut f = tempfile::Builder::new().suffix(".ini").tempfile()?;
        f.write_all(before.as_bytes())?;
        let editor = env::var_os("VISUAL")
            .or_else(|| env::var_os("EDITOR"))
            .context("set VISUAL or EDITOR")?;
        ensure!(
            std::process::Command::new(editor)
                .arg(f.path())
                .status()?
                .success(),
            "editor failed"
        );
        save(&before, &fs::read_to_string(f.path())?)?;
        return Ok(json!({"saved":true}));
    }
    let mut ts = parse(&before)?;
    if cmd == "list" {
        return Ok(json!({"targets":ts.keys().collect::<Vec<_>>()}));
    }
    let name = a.get_one::<String>("name");
    if cmd == "check" && name.is_none() {
        return Ok(json!({"targets":ts.len(),"valid":true}));
    }
    let n = name.unwrap();
    ensure!(valid(n), "use letters, digits, _ or - in names");
    if cmd == "set" {
        let t = ts.entry(n.clone()).or_default();
        let url = a.get_one::<String>("url");
        let host = a.get_one::<String>("host");
        let journey = a.get_one::<String>("journey");
        if let Some(s) = journey {
            t.journey = s.clone()
        }
        if url.is_none() && host.is_none() && journey.is_none() {
            t.url = ask("Page URL?")?;
        }
        if let Some(v) = url {
            t.url = v.clone()
        }
        if let Some(h) = host {
            t.host = h.clone()
        }
        t.check()?;
    } else {
        let t = ts
            .get(n)
            .context("unknown target, run webpnt config list")?;
        match cmd {
            "show" => return Ok(json!({"target":n,"url":t.url,"host":t.host,"journey":t.journey})),
            "check" => return Ok(json!({"valid":true,"target":n})),
            _ => {
                ensure!(
                    a.get_flag("yes") || ask("Remove? Type yes")? == "yes",
                    "cancelled"
                );
                ts.remove(n);
            }
        }
    }
    let mut text = String::new();
    for (k, t) in ts {
        text += &format!("[{k}]\nurl={}\n", t.url);
        if !t.journey.is_empty() {
            text += &format!("journey={}\n", t.journey)
        }
        if !t.host.is_empty() {
            text += &format!("host={}\n", t.host)
        }
    }
    save(&before, &text)?;
    Ok(json!({"target":n,"action":cmd}))
}
pub fn audit(actor: &str, op: &str, ok: bool) -> Result<()> {
    let dir = home()?;
    fs::create_dir_all(&dir)?;
    let mut opts = fs::OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(dir.join("audit.jsonl"))?;
    writeln!(
        f,
        "{}",
        json!({"at":crate::now(),"actor":actor,"operation":op,"ok":ok})
    )?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journey_is_a_bounded_list_of_paths() {
        let mut t = Target::default();
        for bad in [
            "",
            "//external.test",
            "/../other",
            "/next?key=value",
            "https://host/",
            "/ok/,",
            "/a/#frag",
            "/a,/b,/c,/d,/e,/f,/g,/h,/i,/j",
        ] {
            t.journey = bad.into();
            assert!(t.steps().is_err());
        }
        t.journey = "/next/,/".into();
        assert_eq!(t.steps().unwrap(), vec!["/next/", "/"]);
    }
    #[test]
    fn reject() {
        for s in [
            "ftp://example.org",
            "https://x:secret@host/",
            "http://x/?token=secret",
            "http://x/#frag",
            "http://x/\ninvalid=true",
            "http://x/\nhost=other",
        ] {
            assert!(parse(&format!("[x]\nurl={s}")).is_err())
        }
    }
}
