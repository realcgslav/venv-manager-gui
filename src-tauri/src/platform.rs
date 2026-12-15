//! Platform differences and process helpers.
//!
//! Everything machine-specific (home, PATH, env vars) goes through [`Ctx`],
//! so discovery can be tested against a fake home without touching the
//! real process environment.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const IS_WINDOWS: bool = cfg!(windows);
pub const SCRIPTS_DIR: &str = if cfg!(windows) { "Scripts" } else { "bin" };
pub const EXE_SUFFIX: &str = if cfg!(windows) { ".exe" } else { "" };

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Environment variables discovery cares about.
const VARS: &[&str] = &[
    "PYENV_ROOT",
    "WORKON_HOME",
    "CONDA_EXE",
    "UV_PYTHON_INSTALL_DIR",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "LOCALAPPDATA",
    "APPDATA",
];

#[derive(Debug, Clone, Default)]
pub struct Ctx {
    pub home: PathBuf,
    pub path_dirs: Vec<PathBuf>,
    pub vars: HashMap<String, String>,
}

impl Ctx {
    pub fn from_env() -> Self {
        let mut path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        if !IS_WINDOWS {
            for extra in ["/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"] {
                path_dirs.push(PathBuf::from(extra));
            }
        }
        let vars = VARS
            .iter()
            .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
            .collect();
        Self { home: dirs::home_dir().unwrap_or_default(), path_dirs, vars }
    }

    /// A context isolated to `home`, for tests.
    #[cfg(test)]
    pub fn isolated(home: &Path) -> Self {
        Self { home: home.to_path_buf(), path_dirs: vec![], vars: HashMap::new() }
    }

    /// Finds an executable in this context's PATH only (tests use an empty PATH).
    pub fn which(&self, name: &str) -> Option<String> {
        let paths = std::env::join_paths(&self.path_dirs).ok()?;
        let cwd = std::env::current_dir().ok()?;
        which::which_in(name, Some(paths), cwd).ok().map(|p| p.to_string_lossy().into_owned())
    }

    pub fn var(&self, key: &str) -> Option<PathBuf> {
        self.vars.get(key).filter(|v| !v.is_empty()).map(|v| expand_home(v, &self.home))
    }

    pub fn data_dir(&self) -> PathBuf {
        if IS_WINDOWS {
            self.var("LOCALAPPDATA").unwrap_or_else(|| self.home.join("AppData/Local"))
        } else if cfg!(target_os = "macos") {
            self.home.join("Library/Application Support")
        } else {
            self.var("XDG_DATA_HOME").unwrap_or_else(|| self.home.join(".local/share"))
        }
    }

    pub fn cache_dir(&self) -> PathBuf {
        if IS_WINDOWS {
            self.var("LOCALAPPDATA").unwrap_or_else(|| self.home.join("AppData/Local"))
        } else if cfg!(target_os = "macos") {
            self.home.join("Library/Caches")
        } else {
            self.var("XDG_CACHE_HOME").unwrap_or_else(|| self.home.join(".cache"))
        }
    }

    /// Where new environments go unless the user picks a folder.
    pub fn default_venv_home(&self) -> PathBuf {
        self.var("WORKON_HOME").unwrap_or_else(|| self.home.join(".virtualenvs"))
    }
}

pub fn expand_home(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        Some(rest) => home.join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(path),
    }
}

/// Interpreter inside a venv / conda / standalone prefix.
pub fn venv_python(root: &Path) -> Option<PathBuf> {
    let candidates: &[&str] = if IS_WINDOWS {
        &["Scripts/python.exe", "python.exe"]
    } else {
        &["bin/python", "bin/python3"]
    };
    candidates.iter().map(|c| root.join(c)).find(|p| p.is_file())
}

/// The `python.exe` in `WindowsApps` only opens the Microsoft Store.
pub fn is_windows_store_stub(path: &Path) -> bool {
    IS_WINDOWS && path.components().any(|c| c.as_os_str() == OsStr::new("WindowsApps"))
}

/// Resolve an executable on PATH. On Windows this honours PATHEXT and so
/// finds `.bat`/`.cmd` shims such as pyenv-win's `pyenv.bat`. Spawning a bare
/// `pyenv` without resolving it first caused GitHub issue #1.
pub fn which(name: &str) -> Option<String> {
    which::which(name).ok().map(|p| p.to_string_lossy().into_owned())
}

/// A `Command` that never flashes a console window on Windows.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub struct Captured {
    pub ok: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Run to completion with a timeout, reading both pipes concurrently so a
/// chatty process can never dead-lock on a full pipe.
pub fn run_capture(argv: &[String], timeout: Duration) -> Result<Captured, String> {
    let (program, args) = argv.split_first().ok_or("empty command")?;
    let mut child = command(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not run {program}: {e}"))?;

    fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        })
    }
    let out = drain(child.stdout.take().expect("piped"));
    let err = drain(child.stderr.take().expect("piped"));

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                let name = Path::new(program).file_name().unwrap_or_default().to_string_lossy();
                return Err(format!("{name} did not answer within {} s", timeout.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(e) => return Err(e.to_string()),
        }
    };
    Ok(Captured {
        ok: status.success(),
        code: status.code(),
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}
