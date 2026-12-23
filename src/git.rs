//! Git integration through `git.exe`.
//!
//! If the password store (or a subdirectory of it) is a Git work tree, every
//! mutating command creates a commit, matching Unix pass. Nested repositories
//! are supported: the innermost repo that contains the changed file wins.
//!
//! `GIT_DIR` and friends are stripped from the child environment so a parent
//! shell cannot redirect the store's history. `GIT_CEILING_DIRECTORIES` stops
//! Git from walking above the store.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::error::{PassError, Result};
use crate::fs;
use crate::process::{self, StdioMode, Tools};

pub struct GitRepo {
    pub dir: PathBuf,
}

pub struct Git<'a> {
    cfg: &'a Config,
    tools: &'a mut Tools,
}

impl<'a> Git<'a> {
    pub fn new(cfg: &'a Config, tools: &'a mut Tools) -> Self {
        Self { cfg, tools }
    }

    /// Find the innermost Git work tree that contains `path`.
    ///
    /// If `git.exe` is not installed, mutating commands still succeed; they
    /// simply skip the automatic commit. `pass git` itself still requires Git.
    pub fn find_repo(&mut self, path: &Path) -> Result<Option<GitRepo>> {
        let git = match self.tools.git() {
            Ok(path) => path.to_path_buf(),
            Err(_) => return Ok(None),
        };
        let store = lexical_store(&self.cfg.store_dir);
        let mut current = if path.is_dir() {
            path.to_path_buf()
        } else {
            path.parent().unwrap_or(path).to_path_buf()
        };

        loop {
            if !current.starts_with(&store) && current != store {
                break;
            }
            if current.is_dir() {
                let args = vec![
                    OsString::from("-C"),
                    current.as_os_str().to_os_string(),
                    OsString::from("rev-parse"),
                    OsString::from("--is-inside-work-tree"),
                ];
                if let Ok(output) = process::run_with_env_remove(
                    &git,
                    &args,
                    None,
                    StdioMode::CaptureStdout,
                    &git_env(&store),
                    GIT_UNSET,
                    None,
                ) {
                    if output.status == 0
                        && String::from_utf8_lossy(&output.stdout).trim() == "true"
                    {
                        return Ok(Some(GitRepo { dir: current }));
                    }
                }
            }
            if current == store {
                break;
            }
            match current.parent() {
                Some(parent) => current = parent.to_path_buf(),
                None => break,
            }
        }
        Ok(None)
    }

    pub fn add_and_commit(&mut self, path: &Path, message: &str) -> Result<()> {
        self.add_and_commit_with_output(path, message, true)
    }

    /// Same as [`add_and_commit`], but `print_output` controls whether Git's
    /// commit summary is inherited by this process. `pass otp --quiet` uses
    /// the silent form so a HOTP counter update does not clutter stdout.
    pub fn add_and_commit_with_output(
        &mut self,
        path: &Path,
        message: &str,
        print_output: bool,
    ) -> Result<()> {
        let Some(repo) = self.find_repo(path)? else {
            return Ok(());
        };
        let _ = self.run_git(&repo.dir, &["config", "--local", "core.autocrlf", "false"]);
        self.run_git(&repo.dir, &["add", &path_arg(path)])?;
        let status = self.capture_git(&repo.dir, &["status", "--porcelain", &path_arg(path)])?;
        if status.trim().is_empty() {
            return Ok(());
        }
        if print_output {
            self.commit(&repo.dir, message)
        } else {
            self.commit_quiet(&repo.dir, message)
        }
    }

    pub fn rm_and_commit(&mut self, path: &Path, message: &str) -> Result<()> {
        let Some(repo) = self.find_repo(path)? else {
            return Ok(());
        };
        let _ = self.run_git(
            &repo.dir,
            &["rm", "-qr", "--ignore-unmatch", &path_arg(path)],
        );
        let status = self.capture_git(&repo.dir, &["status", "--porcelain"])?;
        if status.trim().is_empty() {
            return Ok(());
        }
        self.commit(&repo.dir, message)
    }

    pub fn commit(&mut self, repo: &Path, message: &str) -> Result<()> {
        let sign = self.capture_git(repo, &["config", "--bool", "--get", "pass.signcommits"])?;
        let mut args = vec!["commit"];
        if sign.trim() == "true" {
            args.push("-S");
        }
        args.push("-m");
        args.push(message);
        self.run_git(repo, &args)
    }

    fn commit_quiet(&mut self, repo: &Path, message: &str) -> Result<()> {
        let sign = self.capture_git(repo, &["config", "--bool", "--get", "pass.signcommits"])?;
        let git = self.tools.git()?.to_path_buf();
        let mut args = vec![
            OsString::from("-C"),
            repo.as_os_str().to_os_string(),
            OsString::from("commit"),
        ];
        if sign.trim() == "true" {
            args.push(OsString::from("-S"));
        }
        args.push(OsString::from("-m"));
        args.push(OsString::from(message));
        let output = process::run_with_env_remove(
            &git,
            &args,
            None,
            StdioMode::CaptureStdout,
            &git_env(&self.cfg.store_dir),
            GIT_UNSET,
            None,
        )?;
        if output.status != 0 {
            return Err(PassError::msg("Error: git commit failed."));
        }
        Ok(())
    }

    pub fn init_store(&mut self) -> Result<()> {
        let git = self.tools.git()?.to_path_buf();
        let store = &self.cfg.store_dir;
        fs::mkdir_p(store)?;

        self.run_git_raw(&git, store, &["init"])?;
        // Keep the store byte-identical to a Linux checkout. Git for Windows
        // otherwise warns that LF will be replaced by CRLF.
        self.run_git(store, &["config", "--local", "core.autocrlf", "false"])?;
        self.run_git(store, &["config", "--local", "core.eol", "lf"])?;
        self.run_git(store, &["add", "."])?;
        self.commit(store, "Add current contents of password store.")?;

        let attributes = store.join(".gitattributes");
        fs::write_file(&attributes, b"*.gpg diff=gpg\n")?;
        self.add_and_commit(&attributes, "Configure git repository for gpg file diff.")?;

        self.run_git(store, &["config", "--local", "diff.gpg.binary", "true"])?;
        let gpg = self.tools.gpg()?.display().to_string();
        let textconv =
            format!("{gpg} -d --quiet --yes --compress-algo=none --batch --no-encrypt-to");
        self.run_git(
            store,
            &["config", "--local", "diff.gpg.textconv", &textconv],
        )?;
        Ok(())
    }

    pub fn passthrough(&mut self, args: &[String]) -> Result<i32> {
        let store = self.cfg.store_dir.clone();
        let repo = self.find_repo(&store)?;
        let Some(repo) = repo else {
            return Err(PassError::msg(format!(
                "Error: the password store is not a git repository. Try \"{} git init\".",
                self.cfg.program
            )));
        };

        // Git may copy files into TMP. Point TMP/TEMP at a private directory
        // for the duration of the command. Encrypted files are the usual
        // payload, so we skip the /dev/shm warning.
        let tmp = crate::temp::SecureTempDir::create(false)?;
        let git = self.tools.git()?.to_path_buf();
        let mut os_args: Vec<OsString> =
            vec![OsString::from("-C"), repo.dir.as_os_str().to_os_string()];
        os_args.extend(args.iter().map(OsString::from));

        let extra = vec![
            ("TMP", tmp.path().as_os_str().to_os_string()),
            ("TEMP", tmp.path().as_os_str().to_os_string()),
            ("TMPDIR", tmp.path().as_os_str().to_os_string()),
            (
                "GIT_CEILING_DIRECTORIES",
                self.cfg
                    .store_dir
                    .parent()
                    .unwrap_or(&self.cfg.store_dir)
                    .as_os_str()
                    .to_os_string(),
            ),
        ];
        let output = process::run_with_env_remove(
            &git,
            &os_args,
            None,
            StdioMode::Inherit,
            &extra,
            GIT_UNSET,
            None,
        )?;
        Ok(output.status)
    }

    fn run_git(&mut self, repo: &Path, args: &[&str]) -> Result<()> {
        let git = self.tools.git()?.to_path_buf();
        self.run_git_raw(&git, repo, args)
    }

    fn run_git_raw(&self, git: &Path, repo: &Path, args: &[&str]) -> Result<()> {
        let mut os_args = vec![OsString::from("-C"), repo.as_os_str().to_os_string()];
        os_args.extend(args.iter().map(|s| OsString::from(*s)));
        let output = process::run_with_env_remove(
            git,
            &os_args,
            None,
            StdioMode::Inherit,
            &git_env(&self.cfg.store_dir),
            GIT_UNSET,
            None,
        )?;
        if output.status != 0 {
            return Err(PassError::msg(format!(
                "Error: git {} failed.",
                args.first().copied().unwrap_or("command")
            )));
        }
        Ok(())
    }

    fn capture_git(&mut self, repo: &Path, args: &[&str]) -> Result<String> {
        let git = self.tools.git()?.to_path_buf();
        let mut os_args = vec![OsString::from("-C"), repo.as_os_str().to_os_string()];
        os_args.extend(args.iter().map(|s| OsString::from(*s)));
        let output = process::run_with_env_remove(
            &git,
            &os_args,
            None,
            StdioMode::CaptureStdout,
            &git_env(&self.cfg.store_dir),
            GIT_UNSET,
            None,
        )?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

const GIT_UNSET: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_NAMESPACE",
    "GIT_INDEX_FILE",
    "GIT_INDEX_VERSION",
    "GIT_OBJECT_DIRECTORY",
    "GIT_COMMON_DIR",
];

fn git_env(store: &Path) -> Vec<(&'static str, OsString)> {
    let ceiling = store.parent().unwrap_or(store).as_os_str().to_os_string();
    vec![("GIT_CEILING_DIRECTORIES", ceiling)]
}

fn path_arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn lexical_store(store: &Path) -> PathBuf {
    store.to_path_buf()
}
