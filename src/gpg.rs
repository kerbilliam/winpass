//! GnuPG wrapper. All cryptography is delegated to `gpg.exe`.
//!
//! Passwords never appear on the command line. Encryption reads plaintext
//! from GPG's stdin; decryption writes plaintext to GPG's stdout, which this
//! process captures into a [`SecretBytes`] buffer.
//!
//! The option set matches Unix pass:
//! `--quiet --yes --compress-algo=none --no-encrypt-to --batch --use-agent`.

use std::ffi::OsString;
use std::path::Path;

use crate::config::Config;
use crate::encoding::{decode_password_bytes, encode_password_bytes};
use crate::error::{PassError, Result};
use crate::fs;
use crate::process::{self, StdioMode, Tools};
use crate::secret::{SecretBytes, SecretString};

pub struct Gpg<'a> {
    cfg: &'a Config,
    tools: &'a mut Tools,
}

impl<'a> Gpg<'a> {
    pub fn new(cfg: &'a Config, tools: &'a mut Tools) -> Self {
        Self { cfg, tools }
    }

    fn program(&mut self) -> Result<std::path::PathBuf> {
        Ok(self.tools.gpg()?.to_path_buf())
    }

    fn base_opts(&self) -> Vec<OsString> {
        let mut opts: Vec<OsString> = self
            .cfg
            .gpg_opts
            .iter()
            .map(|s| OsString::from(s))
            .collect();
        for flag in [
            "--quiet",
            "--yes",
            "--compress-algo=none",
            "--no-encrypt-to",
            "--batch",
            "--use-agent",
        ] {
            opts.push(OsString::from(flag));
        }
        opts
    }

    /// Decrypt `path` and return canonical UTF-8 + LF plaintext.
    pub fn decrypt_file(&mut self, path: &Path) -> Result<SecretString> {
        let program = self.program()?;
        let mut args = vec![OsString::from("--decrypt")];
        args.extend(self.base_opts());
        args.push(path.as_os_str().to_os_string());

        let output = process::run(&program, &args, None, StdioMode::CaptureStdout, &[], None)?;
        if output.status != 0 {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.trim().is_empty() {
                eprint!("{stderr}");
            }
            return Err(PassError::msg(format!(
                "Error: could not decrypt {}.",
                path.display()
            )));
        }
        decode_password_bytes(&output.stdout)
    }

    /// Encrypt canonical plaintext to `path` for `recipients`.
    pub fn encrypt_to_file(
        &mut self,
        recipients: &[String],
        plaintext: &SecretString,
        path: &Path,
    ) -> Result<()> {
        if recipients.is_empty() {
            return Err(PassError::msg(
                "Error: no GPG recipients. Run `pass init your-gpg-id` first.",
            ));
        }

        let encoded = encode_password_bytes(plaintext);
        let program = self.program()?;
        if let Some(parent) = path.parent() {
            fs::mkdir_p(parent)?;
        }

        let tmp = path.with_extension("gpg.tmp");
        let mut args = vec![OsString::from("--encrypt")];
        for recipient in recipients {
            args.push(OsString::from("--recipient"));
            args.push(OsString::from(recipient));
        }
        args.extend(self.base_opts());
        args.push(OsString::from("--output"));
        args.push(tmp.as_os_str().to_os_string());

        let output = process::run(
            &program,
            &args,
            Some(encoded.as_slice()),
            StdioMode::CaptureStdout,
            &[],
            None,
        )?;
        if output.status != 0 {
            let _ = std::fs::remove_file(&tmp);
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.trim().is_empty() {
                eprint!("{stderr}");
            }
            return Err(PassError::msg("Password encryption aborted."));
        }

        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            PassError::io(format!("Could not replace {}", path.display()), e)
        })?;
        Ok(())
    }

    /// Detached-sign `path`, writing `path.sig`.
    pub fn detach_sign(&mut self, path: &Path, signing_keys: &[String]) -> Result<()> {
        let program = self.program()?;
        let mut args = Vec::new();
        args.extend(self.base_opts());
        for key in signing_keys {
            args.push(OsString::from("--default-key"));
            args.push(OsString::from(key));
        }
        args.push(OsString::from("--detach-sign"));
        args.push(path.as_os_str().to_os_string());

        let output = process::run(&program, &args, None, StdioMode::CaptureStdout, &[], None)?;
        if output.status != 0 {
            return Err(PassError::msg("Could not sign .gpg-id."));
        }
        Ok(())
    }

    /// Verify a detached signature and return the fingerprints GnuPG reports.
    pub fn verify_status(&mut self, sig: &Path, file: &Path) -> Result<String> {
        let program = self.program()?;
        let mut args = self
            .cfg
            .gpg_opts
            .iter()
            .map(OsString::from)
            .collect::<Vec<_>>();
        args.push(OsString::from("--verify"));
        args.push(OsString::from("--status-fd=1"));
        args.push(sig.as_os_str().to_os_string());
        args.push(file.as_os_str().to_os_string());

        let output = process::run(&program, &args, None, StdioMode::CaptureStdout, &[], None)?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Encryption-capable subkey IDs for the given recipients, sorted unique.
    pub fn recipient_key_ids(&mut self, recipients: &[String]) -> Result<Vec<String>> {
        if recipients.is_empty() {
            return Ok(Vec::new());
        }
        let program = self.program()?;
        let mut args = self.base_opts();
        args.push(OsString::from("--list-keys"));
        args.push(OsString::from("--with-colons"));
        for recipient in recipients {
            args.push(OsString::from(recipient));
        }
        let output = process::run(&program, &args, None, StdioMode::CaptureStdout, &[], None)?;
        let text = String::from_utf8_lossy(&output.stdout);
        let mut sub_ids = Vec::new();
        let mut pub_ids = Vec::new();
        for line in text.lines() {
            // Colon format: type:validity:length:algo:keyid:...:capabilities
            // Field 11 holds capability letters; `e` means the key can encrypt.
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() < 12 {
                continue;
            }
            let kind = fields[0];
            if kind != "sub" && kind != "pub" {
                continue;
            }
            let validity = fields[1];
            if validity.contains('i') || validity.contains('d') || validity.contains('r') {
                continue;
            }
            let capabilities = fields[11];
            if capabilities.to_ascii_lowercase().contains('e') {
                if kind == "sub" {
                    sub_ids.push(fields[4].to_ascii_uppercase());
                } else {
                    pub_ids.push(fields[4].to_ascii_uppercase());
                }
            }
        }
        // Unix pass compares encryption subkey IDs. Some keys (plain RSA
        // without a subkey) encrypt with the primary key, so fall back to
        // `pub` records when no encryption subkey exists.
        let mut ids = if sub_ids.is_empty() { pub_ids } else { sub_ids };
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    /// Key IDs that an existing `.gpg` file is encrypted to.
    pub fn file_key_ids(&mut self, path: &Path) -> Result<Vec<String>> {
        let program = self.program()?;
        let args = vec![
            OsString::from("-v"),
            OsString::from("--no-secmem-warning"),
            OsString::from("--no-permission-warning"),
            OsString::from("--decrypt"),
            OsString::from("--list-only"),
            OsString::from("--keyid-format"),
            OsString::from("long"),
            path.as_os_str().to_os_string(),
        ];
        let output = process::run(&program, &args, None, StdioMode::CaptureStdout, &[], None)?;
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let mut ids = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("gpg: public key is ") {
                ids.push(rest.trim().to_ascii_uppercase());
            }
        }
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    /// Expand GnuPG group names to their member key IDs.
    pub fn expand_groups(&mut self, recipients: &[String]) -> Result<Vec<String>> {
        let program = self.program()?;
        let mut args = self.base_opts();
        args.push(OsString::from("--list-config"));
        args.push(OsString::from("--with-colons"));
        let output = process::run(&program, &args, None, StdioMode::CaptureStdout, &[], None)?;
        let text = String::from_utf8_lossy(&output.stdout);

        let mut groups = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("cfg:group:") {
                if let Some((name, members)) = rest.split_once(':') {
                    groups.push((name.to_string(), members.to_string()));
                }
            }
        }

        let mut expanded = Vec::new();
        for recipient in recipients {
            if let Some((_, members)) = groups.iter().find(|(name, _)| name == recipient) {
                for member in members.split(';') {
                    let member = member.trim();
                    if !member.is_empty() {
                        expanded.push(member.to_string());
                    }
                }
            } else {
                expanded.push(recipient.clone());
            }
        }
        Ok(expanded)
    }
}

/// Decrypt raw bytes already captured. Used by tests of the encoding layer
/// after GPG has done its work.
#[allow(dead_code)]
pub fn plaintext_from_gpg_stdout(stdout: &[u8]) -> Result<SecretString> {
    decode_password_bytes(stdout)
}

#[allow(dead_code)]
fn _keep_secret_bytes(_: SecretBytes) {}
