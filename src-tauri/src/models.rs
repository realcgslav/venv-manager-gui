use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Declaration order is display order.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum EnvKind {
    Venv,
    Conda,
    Uv,
    Pyenv,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PythonEnv {
    pub id: String,
    pub name: String,
    pub python: PathBuf,
    pub root: PathBuf,
    pub kind: EnvKind,
    /// Where it was found: "Poetry", "pipenv", "PATH", "project"…
    pub source: String,
    pub version: Option<String>,
    pub is_venv: bool,
    pub deletable: bool,
}

impl PythonEnv {
    pub fn new(
        name: impl Into<String>,
        python: PathBuf,
        root: PathBuf,
        kind: EnvKind,
        source: &str,
        version: Option<String>,
    ) -> Self {
        let is_venv = root.join("pyvenv.cfg").is_file();
        let deletable = is_venv || is_conda_env(&root);
        let id = if kind == EnvKind::System { &python } else { &root };
        Self {
            id: id.to_string_lossy().into_owned(),
            name: name.into(),
            python,
            root,
            kind,
            source: source.to_string(),
            version,
            is_venv,
            deletable,
        }
    }
}

/// A named Conda env (`…/envs/<name>`), never a base installation.
pub fn is_conda_env(root: &Path) -> bool {
    root.join("conda-meta").is_dir()
        && root.parent().and_then(|p| p.file_name()).is_some_and(|n| n == "envs")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Package {
    pub name: String,
    pub version: String,
    pub latest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EnvDetails {
    pub version: String,
    pub implementation: String,
    pub architecture: String,
    pub prefix: String,
    pub base_prefix: String,
    pub free_threaded: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvMeta {
    pub size_bytes: Option<u64>,
    /// Unix seconds.
    pub created: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Cmd {
    pub argv: Vec<String>,
    pub title: String,
}

impl std::fmt::Display for Cmd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let parts: Vec<String> = self
            .argv
            .iter()
            .map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() })
            .collect();
        write!(f, "{}", parts.join(" "))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellCommand {
    pub shell: String,
    pub command: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tools {
    pub uv: Option<String>,
    pub pyenv: Option<String>,
    pub conda: Option<String>,
}
