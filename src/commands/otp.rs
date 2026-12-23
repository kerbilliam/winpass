//! `pass otp` — manage TOTP and HOTP tokens stored as `otpauth://` URIs.
//!
//! The command line follows the public pass-otp interface:
//!
//! * `pass otp [code] [--clip] [--quiet] pass-name`
//! * `pass otp insert` / `append` / `uri` / `validate`
//!
//! Store I/O reuses the same decrypt/encrypt path as `pass show` and
//! `pass insert`, so OTP files stay UTF-8 with LF endings.

use crate::cli;
use crate::clipboard;
use crate::config::Config;
use crate::console;
use crate::error::{PassError, Result};
use crate::fs;
use crate::git::Git;
use crate::gpg::Gpg;
use crate::otp::{self, OtpType};
use crate::paths;
use crate::process::Tools;
use crate::qr;
use crate::recipients;
use crate::secret::SecretString;
use crate::store::{self, Target};

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    if args.is_empty() {
        return Err(usage());
    }
    match args[0].as_str() {
        "help" | "--help" | "-h" => {
            print_help(cfg);
            Ok(0)
        }
        "insert" | "add" => insert(cfg, tools, &args[1..], false),
        "append" => insert(cfg, tools, &args[1..], true),
        "uri" => uri(cfg, tools, &args[1..]),
        "validate" => validate(&args[1..]),
        "code" | "show" => code(cfg, tools, &args[1..]),
        _ => code(cfg, tools, args),
    }
}

fn code(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    let args = cli::expand_args(args);
    let mut clip = false;
    let mut quiet = false;
    let mut name = None;
    for arg in &args {
        match arg.as_str() {
            "-c" | "--clip" => clip = true,
            "-q" | "--quiet" => quiet = true,
            other if other.starts_with('-') => return Err(usage()),
            other => {
                if name.is_some() {
                    return Err(usage());
                }
                name = Some(other.to_string());
            }
        }
    }
    let name = name.ok_or_else(usage)?;
    paths::check_sneaky_path(&name)?;
    let name = paths::normalize_pass_name(&name);

    let path = match store::resolve(cfg, &name)? {
        Target::Entry(path) => path,
        _ => {
            return Err(PassError::msg(format!(
                "Error: {name} is not in the password store."
            )));
        }
    };

    let mut gpg = Gpg::new(cfg, tools);
    let plaintext = gpg.decrypt_file(&path)?;
    let line = otp::find_otp_line(plaintext.as_str())?;
    let code = otp::generate_code(&line.uri, otp::unix_now())?;

    if line.uri.otp_type == OtpType::Hotp {
        let updated = otp::replace_hotp_counter(plaintext.as_str(), &line, line.uri.counter + 1);
        let parent = paths::parent_pass_name(&name);
        let recipients = recipients::load_recipients(cfg, &mut gpg, &parent)?;
        gpg.encrypt_to_file(&recipients, &updated, &path)?;
        let mut git = Git::new(cfg, tools);
        git.add_and_commit_with_output(
            &path,
            &format!("Increment HOTP counter for {name}."),
            !quiet,
        )?;
    }

    let secret = SecretString::new(code);
    if clip {
        clipboard::clip(cfg, &secret, &name)?;
    } else {
        println!("{}", secret.as_str());
    }
    Ok(0)
}

fn insert(cfg: &Config, tools: &mut Tools, args: &[String], append: bool) -> Result<i32> {
    let opts = parse_insert_opts(args, append)?;
    let uri = read_otp_uri(&opts)?;
    let parsed = otp::parse_uri(&uri)?;

    let name = if let Some(name) = &opts.name {
        paths::normalize_pass_name(name)
    } else {
        let mut derived = otp::pass_name_from_uri(&parsed);
        if let Some(prefix) = &opts.path {
            let prefix = paths::normalize_pass_name(prefix);
            derived = if prefix.is_empty() {
                derived
            } else {
                format!("{prefix}/{derived}")
            };
        }
        derived
    };
    if name.is_empty() {
        return Err(PassError::msg(
            "Error: could not derive a pass-name from the OTP URI.",
        ));
    }
    paths::check_sneaky_path(&name)?;

    let passfile = paths::entry_path(cfg, &name)?;
    let exists = passfile.is_file();

    if append && !exists {
        return Err(PassError::msg(format!(
            "Error: {name} is not in the password store."
        )));
    }

    let parent = paths::parent_pass_name(&name);
    fs::mkdir_p_verbose(&paths::dir_path(cfg, &parent)?)?;
    let mut gpg = Gpg::new(cfg, tools);
    let recipients = recipients::load_recipients(cfg, &mut gpg, &parent)?;

    let plaintext = if append {
        let current = gpg.decrypt_file(&passfile)?;
        let has_otp = otp::find_otp_line(current.as_str()).is_ok();
        if has_otp && !opts.force {
            let prompt = format!("An OTP URI already exists for {name}. Overwrite it?");
            if !console::yesno(&prompt)? {
                return Err(PassError::msg(""));
            }
        }
        otp::upsert_otp_line(current.as_str(), &uri, true)?
    } else {
        if exists && !opts.force {
            let prompt = format!("An entry already exists for {name}. Overwrite it?");
            if !console::yesno(&prompt)? {
                return Err(PassError::msg(""));
            }
        }
        let mut body = uri.clone();
        body.push('\n');
        SecretString::new(body)
    };

    gpg.encrypt_to_file(&recipients, &plaintext, &passfile)?;
    let action = if append { "Append" } else { "Add" };
    let mut git = Git::new(cfg, tools);
    git.add_and_commit(
        &passfile,
        &format!("{action} OTP secret for {name} to store."),
    )?;
    Ok(0)
}

fn uri(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    let args = cli::expand_args(args);
    let mut clip = false;
    let mut qrcode = false;
    let mut name = None;
    for arg in &args {
        match arg.as_str() {
            "-c" | "--clip" => clip = true,
            "-q" | "--qrcode" => qrcode = true,
            other if other.starts_with('-') => {
                return Err(PassError::msg(
                    "Usage: pass otp uri [--clip,-c | --qrcode,-q] pass-name",
                ));
            }
            other => name = Some(other.to_string()),
        }
    }
    if clip && qrcode {
        return Err(PassError::msg(
            "Usage: pass otp uri [--clip,-c | --qrcode,-q] pass-name",
        ));
    }
    let name = name
        .ok_or_else(|| PassError::msg("Usage: pass otp uri [--clip,-c | --qrcode,-q] pass-name"))?;
    paths::check_sneaky_path(&name)?;

    let path = match store::resolve(cfg, &name)? {
        Target::Entry(path) => path,
        _ => {
            return Err(PassError::msg(format!(
                "Error: {name} is not in the password store."
            )));
        }
    };
    let mut gpg = Gpg::new(cfg, tools);
    let plaintext = gpg.decrypt_file(&path)?;
    let line = otp::find_otp_line(plaintext.as_str())?;
    let secret = SecretString::new(line.uri.raw.clone());

    if clip {
        clipboard::clip(cfg, &secret, &name)?;
    } else if qrcode {
        qr::print_qr(&secret, &name)?;
    } else {
        println!("{}", secret.as_str());
    }
    Ok(0)
}

fn validate(args: &[String]) -> Result<i32> {
    if args.len() != 1 {
        return Err(PassError::msg("Usage: pass otp validate uri"));
    }
    otp::parse_uri(&args[0])?;
    Ok(0)
}

struct InsertOpts {
    force: bool,
    echo: bool,
    secret: bool,
    issuer: Option<String>,
    account: Option<String>,
    path: Option<String>,
    name: Option<String>,
}

fn parse_insert_opts(args: &[String], append: bool) -> Result<InsertOpts> {
    let args = cli::expand_args(args);
    let mut opts = InsertOpts {
        force: false,
        echo: false,
        secret: false,
        issuer: None,
        account: None,
        path: None,
        name: None,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-f" | "--force" => opts.force = true,
            "-e" | "--echo" => opts.echo = true,
            "-s" | "--secret" => opts.secret = true,
            "-i" | "--issuer" => {
                i += 1;
                opts.issuer = Some(args.get(i).cloned().ok_or_else(|| insert_usage(append))?);
            }
            "-a" | "--account" => {
                i += 1;
                opts.account = Some(args.get(i).cloned().ok_or_else(|| insert_usage(append))?);
            }
            "-p" | "--path" if !append => {
                i += 1;
                opts.path = Some(args.get(i).cloned().ok_or_else(|| insert_usage(append))?);
            }
            other if other.starts_with("--issuer=") => {
                opts.issuer = Some(other.trim_start_matches("--issuer=").to_string());
            }
            other if other.starts_with("--account=") => {
                opts.account = Some(other.trim_start_matches("--account=").to_string());
            }
            other if other.starts_with("--path=") && !append => {
                opts.path = Some(other.trim_start_matches("--path=").to_string());
            }
            other if other.starts_with('-') => return Err(insert_usage(append)),
            other => {
                if opts.name.is_some() {
                    return Err(insert_usage(append));
                }
                opts.name = Some(other.to_string());
            }
        }
        i += 1;
    }

    if append && opts.name.is_none() {
        return Err(insert_usage(true));
    }
    if opts.path.is_some() && opts.name.is_some() {
        return Err(PassError::msg(
            "Error: --path is incompatible with the pass-name parameter.",
        ));
    }
    if opts.secret
        && opts.issuer.as_deref().unwrap_or("").is_empty()
        && opts.account.as_deref().unwrap_or("").is_empty()
    {
        return Err(PassError::msg(
            "Error: --secret requires --issuer and/or --account.",
        ));
    }
    if !opts.secret && opts.name.is_none() && opts.path.is_none() && !append {
        // pass-name may still be derived from the URI label.
    }
    Ok(opts)
}

fn read_otp_uri(opts: &InsertOpts) -> Result<String> {
    let prompt_name = opts
        .name
        .clone()
        .or_else(|| opts.account.clone())
        .or_else(|| opts.issuer.clone())
        .unwrap_or_else(|| "OTP".to_string());

    if opts.secret {
        let secret = read_confirmed(
            &format!("Enter secret for {prompt_name}: "),
            &format!("Retype secret for {prompt_name}: "),
            opts.echo,
        )?;
        otp::uri_from_secret(
            secret.as_str(),
            opts.issuer.as_deref(),
            opts.account.as_deref(),
        )
    } else {
        let uri = read_confirmed(
            &format!("Enter otpauth:// URI for {prompt_name}: "),
            &format!("Retype otpauth:// URI for {prompt_name}: "),
            opts.echo,
        )?;
        otp::parse_uri(uri.as_str())?;
        Ok(uri.as_str().trim().to_string())
    }
}

fn read_confirmed(prompt: &str, again_prompt: &str, echo: bool) -> Result<SecretString> {
    if console::stdin_is_terminal() && !echo {
        let first = console::read_password_line(prompt, false)?;
        let second = console::read_password_line(again_prompt, false)?;
        if first.as_str() != second.as_str() {
            return Err(PassError::msg("Error: the entered values do not match."));
        }
        Ok(first)
    } else {
        console::read_password_line(prompt, echo)
    }
}

fn print_help(cfg: &Config) {
    println!(
        "{} otp - Manage one-time-password (OTP) tokens.",
        cfg.program
    );
    println!();
    println!("Usage:");
    println!(
        "    {} otp [code] [--clip,-c] [--quiet,-q] pass-name",
        cfg.program
    );
    println!("        Generate an OTP code and optionally put it on the clipboard.");
    println!(
        "        If put on the clipboard, it will be cleared in {} seconds.",
        cfg.clip_time
    );
    println!("    {} otp insert [--force,-f] [--echo,-e]", cfg.program);
    println!("            [[--secret,-s] [--issuer,-i issuer] [--account,-a account] [--path,-p path-name]]");
    println!("            [pass-name]");
    println!("        Prompt for and insert a new OTP key.");
    println!("    {} otp append [--force,-f] [--echo,-e]", cfg.program);
    println!("            [[--secret,-s] [--issuer,-i issuer] [--account,-a account]]");
    println!("            pass-name");
    println!("        Append an OTP key URI to an existing password file.");
    println!(
        "    {} otp uri [--clip,-c] [--qrcode,-q] pass-name",
        cfg.program
    );
    println!("        Display the key URI stored in pass-name.");
    println!("    {} otp validate uri", cfg.program);
    println!("        Test if the given URI is a valid OTP key URI.");
}

fn usage() -> PassError {
    PassError::msg("Usage: pass otp [code] [--clip,-c] [--quiet,-q] pass-name")
}

fn insert_usage(append: bool) -> PassError {
    if append {
        PassError::msg(
            "Usage: pass otp append [--force,-f] [--echo,-e] [[--secret,-s] [--issuer,-i issuer] [--account,-a account]] pass-name",
        )
    } else {
        PassError::msg(
            "Usage: pass otp insert [--force,-f] [--echo,-e] [[--secret,-s] [--issuer,-i issuer] [--account,-a account] [--path,-p path-name]] [pass-name]",
        )
    }
}
