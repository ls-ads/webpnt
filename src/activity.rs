//! One active run per configured alias. The viewer sees metadata only.
use crate::folders;
use anyhow::{Result, ensure};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

fn dir(alias: &str) -> Result<PathBuf> {
    ensure!(folders::valid(alias), "invalid target");
    let d = folders::home()?.join(format!("activity-{alias}"));
    fs::create_dir_all(&d)?;
    Ok(d.canonicalize()?)
}

fn publish(dir: &Path, name: &str, value: &str) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(value.as_bytes())?;
    file.persist(dir.join(name))?;
    Ok(())
}

pub struct Run {
    _guard: fs::File,
    pub dir: PathBuf,
    id: String,
    start: Instant,
}
impl Run {
    pub fn start(alias: &str, actor: &str, kind: &str, total: usize) -> Result<Self> {
        Self::at(dir(alias)?, actor, kind, total)
    }
    fn at(dir: PathBuf, actor: &str, kind: &str, total: usize) -> Result<Self> {
        let guard = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("lock"))?;
        guard
            .try_lock()
            .map_err(|_| anyhow::anyhow!("a run is already active for this target"))?;
        let id = format!(
            "{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        );
        publish(&dir, "step", "0")?;
        publish(
            &dir,
            "state",
            &format!(
                "{id}\n{kind} · {total} total\nClient  {actor}\nStarted  {}\nNetwork allowed · confirmed",
                crate::now()
            ),
        )?;
        Ok(Self {
            _guard: guard,
            dir,
            id,
            start: Instant::now(),
        })
    }
    pub fn step(&self, n: usize) -> Result<()> {
        ensure!(!self.cancelled(), "cancelled by viewer");
        publish(&self.dir, "step", &n.to_string())
    }
    pub fn cancelled(&self) -> bool {
        read(&self.dir, "stop") == self.id
    }
    pub fn finish(&self, failures: u64) -> Result<()> {
        publish(
            &self.dir,
            "result",
            &format!(
                "{}\nFinished · {failures} failures · {:.1}s",
                self.id,
                self.start.elapsed().as_secs_f32()
            ),
        )
    }
}
fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_default()
}
fn snapshot(dir: &Path) -> Result<(String, String)> {
    let state = read(dir, "state");
    let Some((id, details)) = state.split_once('\n') else {
        return Ok(("Waiting for a confirmed run".into(), String::new()));
    };
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("lock"))?;
    let running = matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock));
    let result = read(dir, "result");
    let stopping = read(dir, "stop") == id;
    let (status, token) = if let Some((key, text)) = result.split_once('\n')
        && key == id
    {
        (text, "")
    } else if running && stopping {
        ("Stop requested", "")
    } else if running {
        ("Running · X stops before the next step", id)
    } else if stopping {
        ("Ended after stop request", "")
    } else {
        ("Interrupted or failed", "")
    };
    let step = read(dir, "step");
    Ok((
        format!("{status}\n{details}\nStep  {step}"),
        token.to_owned(),
    ))
}
pub fn show(alias: &str) -> Result<(String, String)> {
    snapshot(&dir(alias)?)
}
pub fn stop(alias: &str, id: &str) -> Result<()> {
    // Always address the run the person saw. A later run ignores this token.
    if !id.is_empty() {
        publish(&dir(alias)?, "stop", id)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stop_only_the_run_in_view() -> Result<()> {
        let d = tempfile::tempdir()?;
        let run = Run::at(d.path().to_owned(), "mcp:fixture", "HTTP", 3)?;
        assert!(Run::at(d.path().to_owned(), "cli", "HTTP", 3).is_err());
        run.step(1)?;
        let (body, id) = snapshot(d.path())?;
        assert!(body.contains("mcp:fixture") && body.contains("Step  1"));
        publish(d.path(), "stop", &id)?;
        assert!(run.step(2).is_err());
        drop(run);
        let next = Run::at(d.path().to_owned(), "cli", "HTTP", 2)?;
        next.step(1)?;
        next.finish(0)?;
        assert!(snapshot(d.path())?.0.starts_with("Finished"));
        Ok(())
    }
}
