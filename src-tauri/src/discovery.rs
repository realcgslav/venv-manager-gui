//! Find Python interpreters and environments.
//!
//! Sources: PATH (and `py -0p` on Windows), pyenv / pyenv-win, uv-managed
//! Pythons, Conda, virtualenvwrapper, pipenv, Poetry, Hatch, the home folder
//! and any folders the user asks to scan for project `.venv` directories.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::models::{EnvKind, PythonEnv};
use crate::platform::{self as plat, Ctx};

const PROJECT_VENV_NAMES: &[&str] = &[".venv", "venv", ".env", "env"];
const SKIP_DIRS: &[&str] = &["node_modules", ".git", "__pycache__", ".tox", ".nox", "site-packages", "target"];
/// How deep to look for project environments below the home folder.
pub const HOME_DEPTH: usize = 3;
/// How deep to look below folders the user added.
pub const EXTRA_DEPTH: usize = 3;

const VERSION_SNIPPET: &str = "import platform; print(platform.python_version())";

// ---------------------------------------------------------------- helpers

fn subdirs(path: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(path)
        .map(|it| it.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    dirs.sort();
    dirs
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn read_pyvenv_cfg(root: &Path) -> HashMap<String, String> {
    fs::read_to_string(root.join("pyvenv.cfg"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))
        .collect()
}

pub fn version_from_pyvenv_cfg(root: &Path) -> Option<String> {
    let cfg = read_pyvenv_cfg(root);
    // `venv` writes "version", uv/virtualenv write "version_info".
    let raw = cfg.get("version").or_else(|| cfg.get("version_info"))?;
    Some(raw.split('.').take(3).collect::<Vec<_>>().join("."))
}

pub fn probe_version(python: &Path) -> Option<String> {
    let argv = vec![python.to_string_lossy().into_owned(), "-c".into(), VERSION_SNIPPET.into()];
    let out = plat::run_capture(&argv, Duration::from_secs(5)).ok()?;
    let v = out.stdout.trim();
    (out.ok && !v.is_empty()).then(|| v.to_string())
}

fn project_venv_name(root: &Path) -> String {
    let name = file_name(root);
    if PROJECT_VENV_NAMES.contains(&name.to_lowercase().as_str()) {
        root.parent().map(file_name).unwrap_or(name)
    } else {
        name
    }
}

/// Roots of virtual environments below `base` (inclusive), `max_depth` deep.
pub fn find_venvs(base: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(base, max_depth, &mut found);
    found
}

fn walk(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if dir.join("pyvenv.cfg").is_file() {
        found.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    for child in subdirs(dir) {
        let name = file_name(&child);
        if SKIP_DIRS.contains(&name.as_str()) || is_symlink(&child) {
            continue;
        }
        if name.starts_with('.') && !PROJECT_VENV_NAMES.contains(&name.to_lowercase().as_str()) {
            continue;
        }
        walk(&child, depth - 1, found);
    }
}

fn venv_env(root: &Path, source: &str, name: Option<String>) -> Option<PythonEnv> {
    let python = plat::venv_python(root)?;
    Some(PythonEnv::new(
        name.unwrap_or_else(|| file_name(root)),
        python,
        root.to_path_buf(),
        EnvKind::Venv,
        source,
        version_from_pyvenv_cfg(root),
    ))
}

/// `python`, `python3`, `python3.13`, `python3.14t`, optionally `.exe`.
pub fn is_python_exe_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    let Some(rest) = stem.strip_prefix("python") else { return false };
    if rest.is_empty() {
        return true;
    }
    let rest = rest.strip_suffix('t').unwrap_or(rest);
    let mut parts = rest.split('.');
    let major = parts.next().unwrap_or("");
    let minor = parts.next();
    parts.next().is_none()
        && major.len() == 1
        && major.chars().all(|c| c.is_ascii_digit())
        && minor.is_none_or(|m| !m.is_empty() && m.chars().all(|c| c.is_ascii_digit()))
}

// ---------------------------------------------------------------- sources

pub fn pyenv_root(ctx: &Ctx) -> PathBuf {
    let root = ctx.var("PYENV_ROOT").unwrap_or_else(|| ctx.home.join(".pyenv"));
    // pyenv-win keeps versions in .pyenv/pyenv-win/versions.
    if root.join("pyenv-win/versions").is_dir() { root.join("pyenv-win") } else { root }
}

/// Interpreter path pyenv uses (or will use) for `version`.
pub fn pyenv_python(ctx: &Ctx, version: &str) -> PathBuf {
    let root = pyenv_root(ctx).join("versions").join(version);
    if plat::IS_WINDOWS { root.join("python.exe") } else { root.join("bin/python") }
}

fn scan_pyenv(ctx: &Ctx, out: &mut Vec<PythonEnv>) {
    for vdir in subdirs(&pyenv_root(ctx).join("versions")) {
        if is_symlink(&vdir) {
            continue; // pyenv-virtualenv alias; the real env is under envs/
        }
        if vdir.join("pyvenv.cfg").is_file() {
            out.extend(venv_env(&vdir, "pyenv-virtualenv", None));
            continue;
        }
        if let Some(python) = plat::venv_python(&vdir) {
            let name = file_name(&vdir);
            let version = name.starts_with(|c: char| c.is_ascii_digit()).then(|| name.clone());
            out.push(PythonEnv::new(format!("pyenv {name}"), python, vdir.clone(), EnvKind::Pyenv, "pyenv", version));
        }
        for env_root in subdirs(&vdir.join("envs")) {
            out.extend(venv_env(&env_root, "pyenv-virtualenv", None));
        }
    }
}

fn uv_python_dirs(ctx: &Ctx) -> Vec<PathBuf> {
    if let Some(custom) = ctx.var("UV_PYTHON_INSTALL_DIR") {
        return vec![custom];
    }
    let mut dirs = vec![ctx.home.join(".local/share/uv/python")];
    if let Some(appdata) = ctx.var("APPDATA") {
        dirs.push(appdata.join("uv/data/python"));
    }
    if let Some(xdg) = ctx.var("XDG_DATA_HOME") {
        dirs.push(xdg.join("uv/python"));
    }
    dirs
}

fn scan_uv(ctx: &Ctx, out: &mut Vec<PythonEnv>) {
    for base in uv_python_dirs(ctx) {
        for pdir in subdirs(&base) {
            let name = file_name(&pdir);
            // Skip uv's minor-version links (cpython-3.13-…) and cache dirs.
            if is_symlink(&pdir) || name.starts_with('.') {
                continue;
            }
            let Some(python) = plat::venv_python(&pdir) else { continue };
            let parts: Vec<&str> = name.split('-').collect();
            let version = parts.get(1).map(|v| v.to_string());
            let display = match &version {
                Some(v) => format!("{} {v}", parts[0]),
                None => name.clone(),
            };
            out.push(PythonEnv::new(display, python, pdir.clone(), EnvKind::Uv, "uv", version));
        }
    }
}

fn conda_roots(ctx: &Ctx) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = ["miniconda3", "anaconda3", "miniforge3", "mambaforge", "micromamba"]
        .iter()
        .map(|n| ctx.home.join(n))
        .collect();
    if !plat::IS_WINDOWS {
        roots.extend(["/opt/conda", "/opt/miniconda3", "/opt/anaconda3"].map(PathBuf::from));
    }
    if let Some(exe) = ctx.var("CONDA_EXE") {
        roots.extend(exe.parent().and_then(Path::parent).map(Path::to_path_buf));
    }
    // Conda records every env it creates here.
    if let Ok(text) = fs::read_to_string(ctx.home.join(".conda/environments.txt")) {
        roots.extend(text.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from));
    }
    roots
}

fn scan_conda(ctx: &Ctx, out: &mut Vec<PythonEnv>) {
    for root in conda_roots(ctx) {
        if !root.join("conda-meta").is_dir() {
            continue;
        }
        let mut prefixes = vec![root.clone()];
        prefixes.extend(subdirs(&root.join("envs")));
        for prefix in prefixes {
            if !prefix.join("conda-meta").is_dir() {
                continue;
            }
            let Some(python) = plat::venv_python(&prefix) else { continue };
            let is_base = prefix == root && !crate::models::is_conda_env(&prefix);
            let name = if is_base { format!("{} (base)", file_name(&prefix)) } else { file_name(&prefix) };
            out.push(PythonEnv::new(name, python, prefix.clone(), EnvKind::Conda, "conda", None));
        }
    }
}

fn manager_dirs(ctx: &Ctx) -> Vec<(PathBuf, &'static str, usize)> {
    vec![
        (ctx.default_venv_home(), "virtualenvwrapper", 1),
        (ctx.home.join(".local/share/virtualenvs"), "pipenv", 1),
        (ctx.cache_dir().join("pypoetry/virtualenvs"), "Poetry", 1),
        (ctx.data_dir().join("pypoetry/Cache/virtualenvs"), "Poetry", 1),
        (ctx.data_dir().join("hatch/env/virtual"), "Hatch", 3),
    ]
}

fn scan_venv_dirs(ctx: &Ctx, extra: &[PathBuf], scan_home: bool, out: &mut Vec<PythonEnv>) {
    for (folder, source, depth) in manager_dirs(ctx) {
        for root in find_venvs(&folder, depth) {
            out.extend(venv_env(&root, source, None));
        }
    }
    let mut folders: Vec<(PathBuf, usize)> = extra.iter().map(|f| (f.clone(), EXTRA_DEPTH)).collect();
    if scan_home {
        folders.push((ctx.home.clone(), HOME_DEPTH));
    }
    for (folder, depth) in folders {
        for root in find_venvs(&folder, depth) {
            out.extend(venv_env(&root, "project", Some(project_venv_name(&root))));
        }
    }
}

fn windows_py_launcher(ctx: &Ctx) -> Vec<PathBuf> {
    let Some(py) = ctx.which("py") else { return vec![] };
    let Ok(out) = plat::run_capture(&[py, "-0p".into()], Duration::from_secs(5)) else { return vec![] };
    out.stdout
        .lines()
        .filter_map(|line| {
            // " -V:3.12 *        C:\Python312\python.exe"
            let start = line.find(":\\")?.checked_sub(1)?;
            let path = line[start..].trim();
            path.to_lowercase().ends_with(".exe").then(|| PathBuf::from(path))
        })
        .collect()
}

fn scan_path(ctx: &Ctx) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut exes = Vec::new();
    for dir in &ctx.path_dirs {
        if !seen.insert(dir.clone()) || dir.components().any(|c| c.as_os_str() == "shims") {
            continue;
        }
        let Ok(entries) = fs::read_dir(dir) else { continue };
        let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        entries.sort();
        for entry in entries {
            if is_python_exe_name(&file_name(&entry)) && entry.is_file() && !plat::is_windows_store_stub(&entry) {
                exes.push(entry);
            }
        }
    }
    if plat::IS_WINDOWS {
        exes.extend(windows_py_launcher(ctx));
    }
    exes
}

// ---------------------------------------------------------------- public API

fn key(path: &Path) -> String {
    let p = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = p.to_string_lossy().into_owned();
    if plat::IS_WINDOWS { s.to_lowercase() } else { s }
}

/// Every environment found, de-duplicated and sorted by kind then name.
pub fn discover(ctx: &Ctx, extra_dirs: &[PathBuf], scan_home: bool, probe: bool) -> Vec<PythonEnv> {
    let mut candidates = Vec::new();
    scan_venv_dirs(ctx, extra_dirs, scan_home, &mut candidates);
    scan_conda(ctx, &mut candidates);
    scan_uv(ctx, &mut candidates);
    scan_pyenv(ctx, &mut candidates);

    let mut envs: Vec<PythonEnv> = Vec::new();
    let mut seen_roots = HashSet::new();
    let mut seen_exes = HashSet::new();
    let mut add = |env: PythonEnv, envs: &mut Vec<PythonEnv>| {
        // Several system interpreters can share one prefix (/usr): key them
        // by executable instead.
        let root_key = if env.kind == EnvKind::System { key(&env.python) } else { key(&env.root) };
        if !seen_roots.insert(root_key) {
            return;
        }
        if !env.is_venv && !seen_exes.insert(key(&env.python)) {
            return;
        }
        envs.push(env);
    };

    for env in candidates {
        add(env, &mut envs);
    }
    for exe in scan_path(ctx) {
        let parent = exe.parent().unwrap_or(Path::new("/"));
        let prefix = if matches!(file_name(parent).to_lowercase().as_str(), "bin" | "scripts") {
            parent.parent().unwrap_or(parent).to_path_buf()
        } else {
            parent.to_path_buf()
        };
        if prefix.join("pyvenv.cfg").is_file() {
            if let Some(env) = venv_env(&prefix, "PATH", Some(project_venv_name(&prefix))) {
                add(env, &mut envs);
            }
            continue;
        }
        let name = exe.to_string_lossy().into_owned();
        add(PythonEnv::new(name, exe, prefix, EnvKind::System, "PATH", None), &mut envs);
    }

    if probe {
        std::thread::scope(|s| {
            let handles: Vec<_> = envs
                .iter()
                .enumerate()
                .filter(|(_, e)| e.version.is_none())
                .map(|(i, e)| {
                    let python = e.python.clone();
                    (i, s.spawn(move || probe_version(&python)))
                })
                .collect();
            let results: Vec<_> = handles.into_iter().map(|(i, h)| (i, h.join().ok().flatten())).collect();
            for (i, version) in results {
                envs[i].version = version;
            }
        });
    }

    envs.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    envs
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn fake_venv(root: &Path, version: &str) -> PathBuf {
        let scripts = root.join(plat::SCRIPTS_DIR);
        fs::create_dir_all(&scripts).unwrap();
        let python = scripts.join(format!("python{}", plat::EXE_SUFFIX));
        fs::write(&python, "").unwrap();
        fs::write(root.join("pyvenv.cfg"), format!("home = /usr/bin\nversion_info = {version}\n")).unwrap();
        python
    }

    pub fn fake_prefix(root: &Path) -> PathBuf {
        let python = if plat::IS_WINDOWS { root.join("python.exe") } else { root.join("bin/python") };
        fs::create_dir_all(python.parent().unwrap()).unwrap();
        fs::write(&python, "").unwrap();
        python
    }

    fn names(envs: &[PythonEnv]) -> Vec<&str> {
        envs.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn pyvenv_cfg_versions() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("pyvenv.cfg"), "home = /usr\nversion = 3.12.4\n").unwrap();
        assert_eq!(version_from_pyvenv_cfg(dir.path()).as_deref(), Some("3.12.4"));
        fs::write(dir.path().join("pyvenv.cfg"), "version_info = 3.13.0.final.0\n").unwrap();
        assert_eq!(version_from_pyvenv_cfg(dir.path()).as_deref(), Some("3.13.0"));
    }

    #[test]
    fn python_exe_names() {
        for ok in ["python", "python3", "python3.13", "python3.14t", "python.exe", "Python3.12.EXE"] {
            assert!(is_python_exe_name(ok), "{ok}");
        }
        for bad in ["python3-config", "python3.12-config", "pythonw", "python33", "ipython", "python3."] {
            assert!(!is_python_exe_name(bad), "{bad}");
        }
    }

    #[test]
    fn finds_project_venvs_and_skips_junk() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        fake_venv(&base.join("proj-a/.venv"), "3.13.1");
        fake_venv(&base.join("proj-b/venv"), "3.13.1");
        fake_venv(&base.join("proj-c/node_modules/x"), "3.13.1");
        fake_venv(&base.join("deep/a/b/c/.venv"), "3.13.1");
        let mut found: Vec<String> = find_venvs(base, 3)
            .iter()
            .map(|p| p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        found.sort();
        assert_eq!(found, ["proj-a/.venv", "proj-b/venv"]);
    }

    #[test]
    fn discovers_all_sources() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        fake_venv(&home.join(".virtualenvs/tools"), "3.13.1");
        fake_venv(&home.join(".local/share/virtualenvs/app-Xy12"), "3.13.1");
        fake_prefix(&home.join(".pyenv/versions/3.12.7"));
        fake_venv(&home.join(".pyenv/versions/3.12.7/envs/pv"), "3.12.7");
        fake_prefix(&home.join(".local/share/uv/python/cpython-3.14.0-linux-x86_64-gnu"));
        let conda = home.join("miniconda3");
        fake_prefix(&conda);
        fs::create_dir_all(conda.join("conda-meta")).unwrap();
        fake_prefix(&conda.join("envs/ml"));
        fs::create_dir_all(conda.join("envs/ml/conda-meta")).unwrap();
        let projects = dir.path().join("code");
        fake_venv(&projects.join("website/.venv"), "3.11.9");

        let ctx = Ctx::isolated(&home);
        let envs = discover(&ctx, &[projects], false, false);
        let by_name: HashMap<&str, &PythonEnv> = envs.iter().map(|e| (e.name.as_str(), e)).collect();

        assert_eq!(by_name["tools"].source, "virtualenvwrapper");
        assert_eq!(by_name["app-Xy12"].source, "pipenv");
        assert_eq!(by_name["pv"].source, "pyenv-virtualenv");
        assert_eq!(by_name["pyenv 3.12.7"].kind, EnvKind::Pyenv);
        assert_eq!(by_name["pyenv 3.12.7"].version.as_deref(), Some("3.12.7"));
        assert!(!by_name["pyenv 3.12.7"].deletable);
        assert_eq!(by_name["cpython 3.14.0"].kind, EnvKind::Uv);
        assert_eq!(by_name["miniconda3 (base)"].kind, EnvKind::Conda);
        assert!(!by_name["miniconda3 (base)"].deletable);
        assert!(by_name["ml"].deletable);
        assert_eq!(by_name["website"].version.as_deref(), Some("3.11.9"));
        assert!(by_name["website"].deletable);
        let kinds: Vec<EnvKind> = envs.iter().map(|e| e.kind).collect();
        let mut sorted = kinds.clone();
        sorted.sort();
        assert_eq!(kinds, sorted);
    }

    #[test]
    fn deduplicates_and_scans_home() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        fake_venv(&home.join(".virtualenvs/one"), "3.13.1");
        fake_venv(&home.join("Apps/site/.venv"), "3.13.1");
        fake_venv(&home.join("a/b/c/.venv"), "3.13.1"); // too deep for the home scan
        let ctx = Ctx::isolated(home);
        assert_eq!(names(&discover(&ctx, &[home.join(".virtualenvs")], false, false)), ["one"]);
        assert_eq!(names(&discover(&ctx, &[], true, false)), ["one", "site"]);
    }

    #[test]
    fn system_pythons_sharing_a_prefix_are_kept_apart() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("usr/bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join(format!("python3.12{}", plat::EXE_SUFFIX)), "a").unwrap();
        fs::write(bin.join(format!("python3.13{}", plat::EXE_SUFFIX)), "b").unwrap();
        let mut ctx = Ctx::isolated(&dir.path().join("home"));
        ctx.path_dirs = vec![bin];
        let envs = discover(&ctx, &[], false, false);
        assert_eq!(envs.len(), 2);
        assert!(envs.iter().all(|e| e.kind == EnvKind::System && !e.deletable));
    }
}
