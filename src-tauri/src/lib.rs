mod discovery;
mod jobs;
mod models;
mod ops;
mod platform;

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde::Serialize;
use tauri::State;

use models::{Cmd, EnvDetails, EnvMeta, Package, PythonEnv, ShellCommand, Tools};
use ops::CreateRequest;
use platform::Ctx;

struct AppState {
    tools: RwLock<Tools>,
    jobs: Arc<jobs::Jobs>,
}

type Res<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Defaults {
    home: String,
    venv_home: String,
    platform: &'static str,
    scripts_dir: &'static str,
    exe_suffix: &'static str,
    path_separator: char,
}

#[tauri::command]
fn defaults() -> Defaults {
    let ctx = Ctx::from_env();
    Defaults {
        home: ctx.home.to_string_lossy().into(),
        venv_home: ctx.default_venv_home().to_string_lossy().into(),
        platform: std::env::consts::OS,
        scripts_dir: platform::SCRIPTS_DIR,
        exe_suffix: platform::EXE_SUFFIX,
        path_separator: std::path::MAIN_SEPARATOR,
    }
}

#[tauri::command]
async fn tools(state: State<'_, AppState>, refresh: bool) -> Res<Tools> {
    if refresh {
        let fresh = blocking(ops::detect_tools).await?;
        *state.tools.write().unwrap() = fresh;
    }
    Ok(state.tools.read().unwrap().clone())
}

#[tauri::command]
async fn discover_envs(scan_dirs: Vec<String>, scan_home: bool) -> Res<Vec<PythonEnv>> {
    blocking(move || {
        let ctx = Ctx::from_env();
        let dirs: Vec<PathBuf> = scan_dirs.iter().map(|d| platform::expand_home(d, &ctx.home)).collect();
        discovery::discover(&ctx, &dirs, scan_home, true)
    })
    .await
}

/// Opens an environment folder in the system file manager. Done here rather than
/// through the opener plugin's JS API so no blanket path scope is needed.
#[tauri::command]
fn show_in_folder(path: String) -> Res<()> {
    let path = PathBuf::from(path);
    if !path.is_dir() {
        return Err(format!("{} is not a folder", path.display()));
    }
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
async fn env_details(python: String) -> Res<EnvDetails> {
    blocking(move || ops::env_details(Path::new(&python))).await?
}

#[tauri::command]
async fn env_meta(root: String, measure: bool) -> Res<EnvMeta> {
    blocking(move || ops::env_meta(Path::new(&root), measure)).await
}

#[tauri::command]
async fn list_packages(state: State<'_, AppState>, python: String, outdated: bool) -> Res<Vec<Package>> {
    let tools = state.tools.read().unwrap().clone();
    blocking(move || ops::list_packages(Path::new(&python), &tools, outdated)).await?
}

#[tauri::command]
fn activation(env: PythonEnv) -> Vec<ShellCommand> {
    ops::activation_commands(&env)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreatePlan {
    target: String,
    commands: Vec<Cmd>,
}

#[tauri::command]
fn plan_create(state: State<'_, AppState>, request: CreateRequest) -> Res<CreatePlan> {
    let tools = state.tools.read().unwrap().clone();
    let (target, commands) = ops::plan_create(&Ctx::from_env(), &request, &tools)?;
    Ok(CreatePlan { target: target.to_string_lossy().into(), commands })
}

#[tauri::command]
fn package_command(state: State<'_, AppState>, action: String, python: String, names: Vec<String>) -> Res<Cmd> {
    let tools = state.tools.read().unwrap().clone();
    let python = Path::new(&python);
    match action.as_str() {
        "install" => ops::install_command(python, &tools, &names, false),
        "upgrade" => ops::install_command(python, &tools, &names, true),
        "uninstall" => ops::uninstall_command(python, &tools, &names),
        other => Err(format!("unknown action {other}")),
    }
}

#[tauri::command]
fn run_job(app: tauri::AppHandle, state: State<'_, AppState>, commands: Vec<Cmd>) -> u64 {
    state.jobs.start(app, commands)
}

#[tauri::command]
fn cancel_job(state: State<'_, AppState>, id: u64) {
    state.jobs.cancel(id);
}

#[tauri::command]
async fn delete_env(root: String) -> Res<()> {
    blocking(move || ops::delete_env(Path::new(&root), &Ctx::from_env().home)).await?
}

#[tauri::command]
async fn export_requirements(state: State<'_, AppState>, python: String, path: String) -> Res<()> {
    let tools = state.tools.read().unwrap().clone();
    blocking(move || {
        let c = ops::freeze_command(Path::new(&python), &tools);
        let text = ops::run_ok(&c.argv, std::time::Duration::from_secs(60))?;
        std::fs::write(&path, text).map_err(|e| e.to_string())
    })
    .await?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(AppState { tools: RwLock::new(ops::detect_tools()), jobs: Arc::default() })
        .invoke_handler(tauri::generate_handler![
            defaults,
            tools,
            discover_envs,
            env_details,
            env_meta,
            list_packages,
            activation,
            plan_create,
            package_command,
            run_job,
            cancel_job,
            delete_env,
            export_requirements,
            show_in_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Venv Manager");
}
