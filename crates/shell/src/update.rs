//! Looking for, downloading, verifying, and installing new versions from the configured GitHub repo.
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Memory, Release, LARGEST, REPO};
use smooth_core::store;
use smooth_platform::util::{self, thread};
use smooth_platform::web;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// The files next to the program that updating needs: the one to come and the one before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// Once nobody needs them any more.
pub fn clean() {
    for f in [new(&exe()), old(&exe())] {
        let _ = std::fs::remove_file(f);
    }
}

/// GitHub shows a private repository only to those who have signed in, and `gh` has, if it is there.
/// Smooth itself never sees a password or a token.
fn gh(args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new("gh").arg("api").args(args).stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).output().ok()?;
    out.status.success().then_some(out.stdout)
}

pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || {
        let path = format!("repos/{REPO}/releases/latest");
        let text = match web::get(&format!("https://api.github.com/{path}")) {
            Err(e) if web::missing(&e) => Ok(gh(&[&path]).map(|b| String::from_utf8_lossy(&b).into_owned())),
            r => r.map(Some),
        };
        link.send(Msg::Release(match text {
            Ok(t) => t.and_then(|t| release::read(&t)).map_or(Answer::Nothing, Answer::Newest),
            Err(_) => Answer::Silence,
        }));
    });
}

/// Download `r`, verify its size and SHA-256 digest, swap `smooth.exe` in place, and launch the
/// handover helper so the new binary takes over once this copy exits (rolling back if it fails).
pub fn install(link: &Link, r: Release) {
    let link = link.clone();
    thread("update-dl", move || {
        let total = r.size.max(1) as f32;
        let mut last_pct = -1i32;
        let bytes = match web::fetch(&r.url, LARGEST as usize, |got| {
            let pct = ((got as f32 / total).clamp(0.0, 1.0) * 100.0).round() as i32;
            if pct != last_pct {
                last_pct = pct;
                link.send(Msg::UpdateProgress(pct as f32 / 100.0));
            }
        }) {
            Ok(b) => b,
            Err(e) if web::missing(&e) => match gh(&["-H", "Accept: application/octet-stream", &r.api]) {
                Some(b) => b,
                None => return link.send(Msg::UpdateReady(Err(tr("GitHub does not answer").into()))),
            },
            Err(e) => return link.send(Msg::UpdateReady(Err(e.message()))),
        };
        if bytes.len() as u64 != r.size || util::sha256(&bytes) != r.sum {
            return link.send(Msg::UpdateReady(Err(tr("What arrived is not what was published").into())));
        }
        let me = exe();
        let next = new(&me);
        let prev = old(&me);
        if let Err(e) = std::fs::write(&next, &bytes) {
            return link.send(Msg::UpdateReady(Err(e.to_string())));
        }
        let _ = std::fs::remove_file(&prev);
        if let Err(e) = std::fs::rename(&me, &prev) {
            let _ = std::fs::remove_file(&next);
            return link.send(Msg::UpdateReady(Err(e.to_string())));
        }
        if let Err(e) = std::fs::rename(&next, &me) {
            let _ = std::fs::rename(&prev, &me);
            let _ = std::fs::remove_file(&next);
            return link.send(Msg::UpdateReady(Err(e.to_string())));
        }
        let pid = std::process::id().to_string();
        let ver = r.version.to_string();
        let spawned = Command::new(&prev)
            .args(["--handover", &pid, &ver])
            .creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0)
            .spawn();
        if let Err(e) = spawned {
            let _ = std::fs::rename(&me, &next);
            let _ = std::fs::rename(&prev, &me);
            let _ = std::fs::remove_file(&next);
            return link.send(Msg::UpdateReady(Err(e.to_string())));
        }
        link.send(Msg::UpdateReady(Ok(())));
    });
}

/// `Some(true)`: it has ended well. `None`: it is still running after that time.
pub fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The old program, started under its new name: wait for the running copy to end, start the new one,
/// and take its place again if it ends badly or never gets anywhere.
pub fn hand_over(pid: u32, version: &str, args: &[String]) {
    if !guard::ended(pid, Duration::from_secs(20)) {
        smooth_platform::wins::end(pid);
    }
    let me = exe();
    // smooth.old.exe → smooth.exe
    let exe = me.with_extension("").with_extension("exe");
    if exe == me {
        return;
    }
    let start = || Command::new(&exe).args(args).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    let ok = start().is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(20)) {
        // Somebody may have closed it already.
        Some(ok) => ok,
        None if win::there() => true,
        None => {
            let _ = p.kill();
            false
        }
    });
    if ok {
        return;
    }
    // Its guard may still be busy with the taskbar, so the file can be renamed but not deleted.
    let _ = std::fs::remove_file(new(&exe));
    if std::fs::rename(&exe, new(&exe)).and_then(|_| std::fs::rename(&me, &exe)).is_ok() {
        let mut m: Memory = store::load(&memory_file());
        m.failed = version.into();
        let _ = store::save(&memory_file(), &m);
    }
    let _ = start();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\smooth.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\smooth.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
}
