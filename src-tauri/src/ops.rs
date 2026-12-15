//! Commands for environment and package operations.
//!
//! Commands are plain argv lists, so the job runner can stream them and tests
//! can check them without running anything. uv is used when it is installed
//! (fast, and it can download any Python version); otherwise the stdlib
//! `venv` module and `pip`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::Deserialize;

use crate::discovery::pyenv_python;
use crate::models::{Cmd, EnvDetails, EnvKind, EnvMeta, Package, PythonEnv, ShellCommand, Tools};
use crate::platform::{self as plat, Ctx};

pub type Result<T> = std::result::Result<T, String>;

pub fn detect_tools() -> Tools {
    Tools {
        uv: plat::which("uv"),
        pyenv: plat::which("pyenv"),
        conda: plat::which("conda").or_else(|| plat::which("mamba")).or_else(|| plat::which("micromamba")),
    }
}

fn cmd(argv: Vec<String>, title: impl Into<String>) -> Cmd {
    Cmd { argv, title: title.into() }
}

fn s(x: impl AsRef<str>) -> String {
    x.as_ref().to_string()
}

fn p(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

// ---------------------------------------------------------------- create

pub fn validate_env_name(name: &str, location: &Path) -> Result<PathBuf> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a name for the environment.".into());
    }
    if !name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_')) || name.starts_with('.') {
        return Err("Use only letters, digits, '.', '-' and '_' in the name.".into());
    }
    let target = location.join(name);
    if target.exists() && fs::read_dir(&target).map(|mut d| d.next().is_some()).unwrap_or(true) {
        return Err(format!("{} already exists and is not empty.", target.display()));
    }
    Ok(target)
}

/// `3.13`, `3.12.4`, `3.14t`, `pypy@3.11`, `cpython-3.13`…
pub fn is_version_spec(text: &str) -> bool {
    let t = text.trim().to_lowercase();
    let mut rest = t.as_str();
    for prefix in ["cpython", "pypy", "graalpy"] {
        if let Some(r) = rest.strip_prefix(prefix) {
            rest = r.strip_prefix(['@', '-']).unwrap_or(r);
            break;
        }
    }
    let numeric_end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    let (numbers, suffix) = rest.split_at(numeric_end);
    let parts: Vec<&str> = numbers.split('.').collect();
    !numbers.is_empty()
        && parts.len() <= 3
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        && suffix.chars().all(|c| c.is_ascii_alphanumeric() || c == '+')
}

fn is_plain_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    (2..=3).contains(&parts.len()) && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequest {
    pub name: String,
    pub location: String,
    /// Path to an interpreter, or a version such as `3.13`.
    pub interpreter: String,
    pub seed_pip: bool,
    pub system_site_packages: bool,
    pub packages: Vec<String>,
}

pub fn create_env_commands(
    ctx: &Ctx,
    target: &Path,
    interpreter: &str,
    tools: &Tools,
    seed_pip: bool,
    system_site_packages: bool,
) -> Result<Vec<Cmd>> {
    let interpreter = interpreter.trim();
    if interpreter.is_empty() {
        return Err("Choose a base interpreter or type a Python version.".into());
    }
    let as_path = plat::expand_home(interpreter, &ctx.home);
    let is_path = as_path.is_file();
    if !is_path && !is_version_spec(interpreter) {
        return Err(format!("“{interpreter}” is neither an existing interpreter nor a Python version."));
    }
    let title = format!("Create {}", target.file_name().unwrap_or_default().to_string_lossy());

    if let Some(uv) = &tools.uv {
        let mut argv = vec![s(uv), s("venv"), s("--python"), if is_path { p(&as_path) } else { s(interpreter) }];
        if seed_pip {
            argv.push(s("--seed"));
        }
        if system_site_packages {
            argv.push(s("--system-site-packages"));
        }
        argv.push(p(target));
        return Ok(vec![cmd(argv, title)]);
    }

    let mut commands = Vec::new();
    let base = if is_path {
        p(&as_path)
    } else if let (Some(pyenv), true) = (&tools.pyenv, is_plain_version(interpreter)) {
        commands.push(cmd(
            vec![s(pyenv), s("install"), s("-s"), s(interpreter)],
            format!("Install Python {interpreter}"),
        ));
        p(&pyenv_python(ctx, interpreter))
    } else {
        return Err(format!(
            "Python {interpreter} is not installed.\n\nInstall uv (docs.astral.sh/uv) to have it downloaded \
             automatically, or pick an installed interpreter."
        ));
    };
    let mut argv = vec![base, s("-m"), s("venv")];
    if !seed_pip {
        argv.push(s("--without-pip"));
    }
    if system_site_packages {
        argv.push(s("--system-site-packages"));
    }
    argv.push(p(target));
    commands.push(cmd(argv, title));
    Ok(commands)
}

pub fn plan_create(ctx: &Ctx, req: &CreateRequest, tools: &Tools) -> Result<(PathBuf, Vec<Cmd>)> {
    let location = plat::expand_home(req.location.trim(), &ctx.home);
    let target = validate_env_name(&req.name, &location)?;
    let mut commands =
        create_env_commands(ctx, &target, &req.interpreter, tools, req.seed_pip, req.system_site_packages)?;
    let specs: Vec<String> = req.packages.iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    if !specs.is_empty() {
        if tools.uv.is_none() && !req.seed_pip {
            return Err("Installing packages needs pip: turn on “Include pip”.".into());
        }
        let python = target.join(plat::SCRIPTS_DIR).join(format!("python{}", plat::EXE_SUFFIX));
        commands.push(install_command(&python, tools, &specs, false)?);
    }
    Ok((target, commands))
}

// ---------------------------------------------------------------- delete

/// Delete an environment folder after strict safety checks. The checks run
/// here, on the real filesystem, never trusting what the UI says it is.
pub fn delete_env(root: &Path, home: &Path) -> Result<()> {
    let root = fs::canonicalize(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let home = fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    if root == home || root.components().count() < 3 {
        return Err(format!("Refusing to delete {}.", root.display()));
    }
    let is_venv = root.join("pyvenv.cfg").is_file();
    if !is_venv && !crate::models::is_conda_env(&root) {
        return Err(format!(
            "{} is not a virtual environment or Conda env. Base interpreters can't be deleted here.",
            root.display()
        ));
    }
    remove_dir_all_writable(&root).map_err(|e| format!("Could not delete {}: {e}", root.display()))
}

fn remove_dir_all_writable(root: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(root) {
        Ok(()) => Ok(()),
        // Windows refuses to delete read-only files; clear the flag and retry.
        Err(_) if plat::IS_WINDOWS => {
            clear_readonly(root);
            fs::remove_dir_all(root)
        }
        Err(e) => Err(e),
    }
}

fn clear_readonly(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if let Ok(meta) = fs::symlink_metadata(&path) {
            let mut perms = meta.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = fs::set_permissions(&path, perms);
            if meta.is_dir() {
                clear_readonly(&path);
            }
        }
    }
}

// ---------------------------------------------------------------- packages

fn pip_base(python: &Path, tools: &Tools) -> Vec<String> {
    match &tools.uv {
        Some(uv) => vec![s(uv), s("pip")],
        None => vec![p(python), s("-m"), s("pip")],
    }
}

/// uv needs the interpreter explicitly; pip already runs inside it.
fn with_target(mut argv: Vec<String>, python: &Path, tools: &Tools) -> Vec<String> {
    if tools.uv.is_some() {
        argv.extend([s("--python"), p(python)]);
    } else {
        argv.push(s("--disable-pip-version-check"));
    }
    argv
}

pub fn list_packages_command(python: &Path, tools: &Tools, outdated: bool) -> Cmd {
    let mut argv = pip_base(python, tools);
    argv.extend([s("list"), s("--format"), s("json")]);
    if outdated {
        argv.push(s("--outdated"));
    }
    cmd(with_target(argv, python, tools), if outdated { "Check for updates" } else { "List packages" })
}

pub fn install_command(python: &Path, tools: &Tools, specs: &[String], upgrade: bool) -> Result<Cmd> {
    let specs: Vec<String> =
        specs.iter().map(|x| x.trim().trim_matches(['\'', '"']).to_string()).filter(|x| !x.is_empty()).collect();
    if specs.is_empty() {
        return Err("Enter at least one package.".into());
    }
    let mut argv = pip_base(python, tools);
    argv.push(s("install"));
    if upgrade {
        argv.push(s("--upgrade"));
    }
    let mut argv = with_target(argv, python, tools);
    let title = format!("{} {}", if upgrade { "Upgrade" } else { "Install" }, specs.join(", "));
    argv.extend(specs);
    Ok(cmd(argv, title))
}

pub fn uninstall_command(python: &Path, tools: &Tools, names: &[String]) -> Result<Cmd> {
    if names.is_empty() {
        return Err("Select at least one package.".into());
    }
    let mut argv = pip_base(python, tools);
    argv.push(s("uninstall"));
    if tools.uv.is_none() {
        argv.push(s("--yes"));
    }
    let mut argv = with_target(argv, python, tools);
    argv.extend(names.iter().cloned());
    Ok(cmd(argv, format!("Uninstall {}", names.join(", "))))
}

pub fn freeze_command(python: &Path, tools: &Tools) -> Cmd {
    let mut argv = pip_base(python, tools);
    argv.push(s("freeze"));
    cmd(with_target(argv, python, tools), "Export requirements")
}

#[derive(Deserialize)]
struct RawPackage {
    name: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    latest_version: Option<String>,
}

pub fn parse_package_list(output: &str) -> Result<Vec<Package>> {
    // pip may print warnings before the JSON array.
    let Some(start) = output.find('[') else { return Ok(vec![]) };
    let raw: Vec<RawPackage> = serde_json::from_str(output[start..].trim()).map_err(|e| e.to_string())?;
    let mut pkgs: Vec<Package> = raw
        .into_iter()
        .map(|r| Package { name: r.name, version: r.version.unwrap_or_else(|| "?".into()), latest: r.latest_version })
        .collect();
    pkgs.sort_by_key(|p| p.name.to_lowercase());
    Ok(pkgs)
}

fn friendly_error(out: &plat::Captured) -> String {
    let text = if out.stderr.trim().is_empty() { &out.stdout } else { &out.stderr };
    if text.contains("No module named pip") {
        return "pip is not installed here. Install uv, or recreate the environment with pip.".into();
    }
    text.trim()
        .lines()
        .last()
        .map(str::to_string)
        .unwrap_or_else(|| format!("exit code {}", out.code.unwrap_or(-1)))
}

pub fn run_ok(argv: &[String], timeout: Duration) -> Result<String> {
    let out = plat::run_capture(argv, timeout)?;
    if out.ok { Ok(out.stdout) } else { Err(friendly_error(&out)) }
}

pub fn list_packages(python: &Path, tools: &Tools, outdated: bool) -> Result<Vec<Package>> {
    let c = list_packages_command(python, tools, outdated);
    parse_package_list(&run_ok(&c.argv, Duration::from_secs(if outdated { 180 } else { 60 }))?)
}

// ---------------------------------------------------------------- inspection

const INFO_SCRIPT: &str = r#"
import json, platform, sys, sysconfig
print(json.dumps({
    "version": platform.python_version(),
    "implementation": platform.python_implementation(),
    "architecture": platform.machine() or platform.architecture()[0],
    "prefix": sys.prefix,
    "base_prefix": getattr(sys, "base_prefix", sys.prefix),
    "free_threaded": bool(sysconfig.get_config_var("Py_GIL_DISABLED")),
}))
"#;

#[derive(Deserialize)]
struct RawInfo {
    version: String,
    implementation: String,
    architecture: String,
    prefix: String,
    base_prefix: String,
    free_threaded: bool,
}

pub fn env_details(python: &Path) -> Result<EnvDetails> {
    let out = run_ok(&[p(python), s("-c"), s(INFO_SCRIPT)], Duration::from_secs(15))?;
    let last = out.trim().lines().last().unwrap_or_default();
    let r: RawInfo = serde_json::from_str(last).map_err(|e| e.to_string())?;
    Ok(EnvDetails {
        version: r.version,
        implementation: r.implementation,
        architecture: r.architecture,
        prefix: r.prefix,
        base_prefix: r.base_prefix,
        free_threaded: r.free_threaded,
    })
}

/// Total size in bytes, without following symlinks.
pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                stack.push(entry.path());
            } else if ft.is_file() {
                total += entry.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    total
}

pub fn env_meta(root: &Path, measure: bool) -> EnvMeta {
    let created = [root.join("pyvenv.cfg"), root.join("conda-meta")]
        .iter()
        .find_map(|m| fs::metadata(m).and_then(|md| md.modified()).ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64);
    EnvMeta { size_bytes: measure.then(|| dir_size(root)), created }
}

// ---------------------------------------------------------------- activation

pub fn activation_commands(env: &PythonEnv) -> Vec<ShellCommand> {
    let mut out = Vec::new();
    let mut add = |shell: &str, command: String| out.push(ShellCommand { shell: shell.into(), command });
    let root = &env.root;
    if env.kind == EnvKind::Conda {
        add("Conda", format!("conda activate \"{}\"", root.display()));
        return out;
    }
    if env.is_venv {
        let scripts = root.join(plat::SCRIPTS_DIR);
        if plat::IS_WINDOWS {
            add("PowerShell", format!("& \"{}\"", scripts.join("Activate.ps1").display()));
            add("cmd.exe", format!("\"{}\"", scripts.join("activate.bat").display()));
            add("Git Bash", format!("source \"{}\"", p(&scripts.join("activate")).replace('\\', "/")));
        } else {
            add("bash / zsh", format!("source \"{}\"", scripts.join("activate").display()));
            for (shell, file, verb) in [
                ("fish", "activate.fish", "source"),
                ("nushell", "activate.nu", "overlay use"),
                ("csh / tcsh", "activate.csh", "source"),
            ] {
                if scripts.join(file).exists() {
                    add(shell, format!("{verb} \"{}\"", scripts.join(file).display()));
                }
            }
        }
        add("uv run", format!("uv run --python \"{}\" python", env.python.display()));
        return out;
    }
    if env.kind == EnvKind::Pyenv {
        add("pyenv", format!("pyenv shell {}", root.file_name().unwrap_or_default().to_string_lossy()));
    }
    add("Run directly", format!("\"{}\"", env.python.display()));
    add("New venv", format!("\"{}\" -m venv .venv", env.python.display()));
    out
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::tests::fake_venv;

    fn uv() -> Tools {
        Tools { uv: Some("/opt/uv".into()), ..Default::default() }
    }

    #[test]
    fn version_specs() {
        for ok in ["3.13", "3.12.4", "3.14t", "pypy@3.11", "cpython-3.13", "graalpy3.11"] {
            assert!(is_version_spec(ok), "{ok}");
        }
        for bad in ["", "python", "../x", "3.13; rm -rf /", "3..1", "1.2.3.4"] {
            assert!(!is_version_spec(bad), "{bad}");
        }
    }

    #[test]
    fn validates_names() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(validate_env_name(" demo ", dir.path()).unwrap(), dir.path().join("demo"));
        assert!(validate_env_name("", dir.path()).is_err());
        assert!(validate_env_name("a/b", dir.path()).is_err());
        assert!(validate_env_name("..", dir.path()).is_err());
        fake_venv(&dir.path().join("taken"), "3.13.1");
        assert!(validate_env_name("taken", dir.path()).is_err());
    }

    #[test]
    fn create_with_uv_downloads_version() {
        let ctx = Ctx::default();
        let target = PathBuf::from("/envs/e");
        let cmds = create_env_commands(&ctx, &target, "3.13", &uv(), true, false).unwrap();
        assert_eq!(cmds[0].argv, ["/opt/uv", "venv", "--python", "3.13", "--seed", "/envs/e"]);
    }

    #[test]
    fn create_without_uv_uses_stdlib_venv() {
        let dir = tempfile::tempdir().unwrap();
        let py = fake_venv(&dir.path().join("base"), "3.13.1");
        let target = dir.path().join("e");
        let cmds = create_env_commands(&Ctx::default(), &target, &p(&py), &Tools::default(), false, true).unwrap();
        assert_eq!(cmds[0].argv, [p(&py), s("-m"), s("venv"), s("--without-pip"), s("--system-site-packages"), p(&target)]);
    }

    #[test]
    fn create_version_without_uv_calls_resolved_pyenv() {
        // Issue #1: pyenv must be run through its resolved path (pyenv.bat on
        // Windows), and `pyenv virtualenv` (absent from pyenv-win) is not used.
        let tools = Tools { pyenv: Some(r"C:\Users\me\.pyenv\pyenv-win\bin\pyenv.bat".into()), ..Default::default() };
        let cmds = create_env_commands(&Ctx::default(), Path::new("/e"), "3.12.7", &tools, true, false).unwrap();
        assert_eq!(cmds[0].argv, [tools.pyenv.clone().unwrap(), s("install"), s("-s"), s("3.12.7")]);
        assert_eq!(&cmds[1].argv[1..3], ["-m", "venv"]);
        assert!(cmds[1].argv[0].contains("3.12.7"));
        assert!(!cmds.iter().any(|c| c.argv.contains(&s("virtualenv"))));
    }

    #[test]
    fn create_version_without_tools_explains() {
        let err = create_env_commands(&Ctx::default(), Path::new("/e"), "3.13", &Tools::default(), true, false);
        assert!(err.unwrap_err().contains("uv"));
    }

    #[test]
    fn package_commands() {
        let py = PathBuf::from("/envs/e/bin/python");
        assert_eq!(
            list_packages_command(&py, &uv(), false).argv,
            ["/opt/uv", "pip", "list", "--format", "json", "--python", "/envs/e/bin/python"]
        );
        assert_eq!(
            list_packages_command(&py, &Tools::default(), true).argv,
            ["/envs/e/bin/python", "-m", "pip", "list", "--format", "json", "--outdated", "--disable-pip-version-check"]
        );
        let c = install_command(&py, &uv(), &[s("rich"), s("'httpx>=0.28'")], true).unwrap();
        assert_eq!(&c.argv[c.argv.len() - 2..], ["rich", "httpx>=0.28"]);
        assert!(uninstall_command(&py, &Tools::default(), &[s("rich")]).unwrap().argv.contains(&s("--yes")));
        assert!(!uninstall_command(&py, &uv(), &[s("rich")]).unwrap().argv.contains(&s("--yes")));
        assert!(install_command(&py, &uv(), &[s("  ")], false).is_err());
    }

    #[test]
    fn parses_package_list_after_warnings() {
        let out = "WARNING: x\n[{\"name\": \"Zed\", \"version\": \"1\"}, \
                   {\"name\": \"alpha\", \"version\": \"2\", \"latest_version\": \"3\"}]";
        let pkgs = parse_package_list(out).unwrap();
        assert_eq!(pkgs[0], Package { name: s("alpha"), version: s("2"), latest: Some(s("3")) });
        assert_eq!(pkgs[1].name, "Zed");
    }

    #[test]
    fn delete_refuses_non_environments() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("not-an-env");
        fs::create_dir_all(fake.join("bin")).unwrap();
        assert!(delete_env(&fake, dir.path()).is_err());
        assert!(fake.exists());
        assert!(delete_env(dir.path(), dir.path()).is_err());
        let venv = dir.path().join("real");
        fake_venv(&venv, "3.13.1");
        delete_env(&venv, dir.path()).unwrap();
        assert!(!venv.exists());
    }

    #[test]
    fn activation_for_venv() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("e");
        let python = fake_venv(&root, "3.13.1");
        let env = PythonEnv::new("e", python, root.clone(), EnvKind::Venv, "project", None);
        let cmds = activation_commands(&env);
        assert!(cmds[0].command.contains(&p(&root)));
    }

    /// End-to-end with the Python running these tests, when there is one.
    #[test]
    fn real_create_inspect_delete() {
        let Some(python) = plat::which("python3").or_else(|| plat::which("python")) else { return };
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("real");
        for c in create_env_commands(&Ctx::default(), &target, &python, &Tools::default(), false, false).unwrap() {
            run_ok(&c.argv, Duration::from_secs(120)).unwrap();
        }
        let ctx = Ctx::isolated(dir.path());
        let envs = crate::discovery::discover(&ctx, &[dir.path().to_path_buf()], false, true);
        let env = envs.iter().find(|e| e.root == target).expect("found");
        assert!(env.deletable && env.version.is_some());
        let details = env_details(&env.python).unwrap();
        assert_eq!(fs::canonicalize(&details.prefix).unwrap(), fs::canonicalize(&target).unwrap());
        assert!(env_meta(&target, true).size_bytes.unwrap() > 0);
        delete_env(&target, dir.path()).unwrap();
        assert!(!target.exists());
    }
}
