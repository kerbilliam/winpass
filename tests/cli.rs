//! End-to-end tests that drive the `pass` binary against a throwaway store.
//!
//! These tests create a temporary GnuPG home and password store. They never
//! touch `%USERPROFILE%\.password-store` or the user's real keyring.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

fn pass_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_pass"))
}

struct Fixture {
    root: PathBuf,
    gnupg: PathBuf,
    store: PathBuf,
    fingerprint: String,
}

fn fixture() -> &'static Fixture {
    static FIXTURE: OnceLock<Fixture> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        let root = std::env::temp_dir().join(format!(
            "winpass-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let gnupg = root.join("gnupg");
        let store = root.join("store");
        fs::create_dir_all(&gnupg).unwrap();

        let params = root.join("keyparams");
        fs::write(
            &params,
            "%no-protection\nKey-Type: RSA\nKey-Length: 2048\nName-Real: pass-test\nName-Email: test@winpass.local\nExpire-Date: 0\n",
        )
        .unwrap();

        let status = Command::new("gpg")
            .args(["--batch", "--generate-key"])
            .arg(&params)
            .env("GNUPGHOME", &gnupg)
            .status()
            .expect("gpg.exe is required for integration tests");
        assert!(status.success(), "failed to generate test key");

        let output = Command::new("gpg")
            .args(["--list-secret-keys", "--with-colons"])
            .env("GNUPGHOME", &gnupg)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        let fingerprint = text
            .lines()
            .find(|line| line.starts_with("fpr:"))
            .and_then(|line| line.split(':').nth(9))
            .expect("fingerprint")
            .to_string();

        Fixture {
            root,
            gnupg,
            store,
            fingerprint,
        }
    })
}

fn pass(args: &[&str]) -> std::process::Output {
    let fx = fixture();
    Command::new(pass_bin())
        .args(args)
        .env("GNUPGHOME", &fx.gnupg)
        .env("PASSWORD_STORE_DIR", &fx.store)
        .env("PASSWORD_STORE_CLIP_TIME", "1")
        .output()
        .unwrap()
}

fn pass_stdin(args: &[&str], stdin: &str) -> std::process::Output {
    let fx = fixture();
    let mut child = Command::new(pass_bin())
        .args(args)
        .env("GNUPGHOME", &fx.gnupg)
        .env("PASSWORD_STORE_DIR", &fx.store)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn stdout_text(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn help_and_version() {
    let version = pass(&["version"]);
    assert!(version.status.success());
    assert!(stdout_text(&version).contains("password manager"));

    let help = pass(&["help"]);
    assert!(help.status.success());
    assert!(stdout_text(&help).contains("Usage:"));
}

#[test]
fn init_insert_show_roundtrip() {
    let fx = fixture();
    let init = pass(&["init", &fx.fingerprint]);
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );

    let insert = pass_stdin(&["insert", "-e", "cred1"], "Hello world\n");
    assert!(
        insert.status.success(),
        "{}",
        String::from_utf8_lossy(&insert.stderr)
    );

    let show = pass(&["show", "cred1"]);
    assert!(show.status.success());
    assert_eq!(stdout_text(&show), "Hello world\n");
    // Canonical store form is UTF-8 with LF, never CRLF.
    assert!(!show.stdout.contains(&b'\r'));
}

#[test]
fn clip_redirect_to_null_does_not_hang() {
    let fx = fixture();
    let _ = pass(&["init", &fx.fingerprint]);
    let _ = pass_stdin(&["insert", "-fe", "clip-hang"], "clip-secret\n");

    let pass_exe = pass_bin();
    let command = format!(
        "& '{}' show --clip clip-hang *> $null; exit $LASTEXITCODE",
        pass_exe.display()
    );
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &command])
        .env("GNUPGHOME", &fx.gnupg)
        .env("PASSWORD_STORE_DIR", &fx.store)
        .env("PASSWORD_STORE_CLIP_TIME", "20")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(
                status.success(),
                "redirected clip command failed: {}",
                status
            );
            break;
        }
        if start.elapsed() > std::time::Duration::from_secs(8) {
            let _ = child.kill();
            panic!("pass show --clip *> $null hung; a child likely inherited the redirected pipes");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn rejects_sneaky_paths() {
    let output = pass(&["show", "../secret"]);
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("sneaky path"));
}

#[test]
fn generate_and_grep() {
    let fx = fixture();
    let _ = pass(&["init", &fx.fingerprint]);
    let generated = pass(&["generate", "-f", "gen1", "18"]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );

    let show = pass(&["show", "gen1"]);
    let password = stdout_text(&show);
    assert_eq!(password.trim_end().chars().count(), 18);

    let _ = pass_stdin(&["insert", "-fe", "notes"], "hello grep target\n");
    let grep = pass(&["grep", "grep"]);
    assert!(grep.status.success());
    assert!(stdout_text(&grep).contains("notes"));
}

#[test]
fn mv_cp_rm() {
    let fx = fixture();
    let _ = pass(&["init", &fx.fingerprint]);
    let _ = pass_stdin(&["insert", "-fe", "alpha"], "move-me\n");

    let mv = pass(&["mv", "-f", "alpha", "beta"]);
    assert!(
        mv.status.success(),
        "{}",
        String::from_utf8_lossy(&mv.stderr)
    );
    assert_eq!(stdout_text(&pass(&["show", "beta"])), "move-me\n");

    let cp = pass(&["cp", "-f", "beta", "gamma"]);
    assert!(
        cp.status.success(),
        "{}",
        String::from_utf8_lossy(&cp.stderr)
    );
    assert_eq!(stdout_text(&pass(&["show", "gamma"])), "move-me\n");

    let rm = pass(&["rm", "-f", "gamma"]);
    assert!(rm.status.success());
    assert!(!pass(&["show", "gamma"]).status.success());
}

#[test]
fn otp_hotp_roundtrip_and_validate() {
    let fx = fixture();
    let _ = pass(&["init", &fx.fingerprint]);

    let uri = "otpauth://hotp/Example:alice?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Example&counter=0";
    let insert = pass_stdin(&["otp", "insert", "-e", "hotp-secret"], &format!("{uri}\n"));
    assert!(
        insert.status.success(),
        "{}",
        String::from_utf8_lossy(&insert.stderr)
    );

    let stored = pass(&["otp", "uri", "hotp-secret"]);
    assert!(stored.status.success());
    assert_eq!(stdout_text(&stored).trim(), uri);
    assert!(!stored.stdout.contains(&b'\r'));

    // RFC 4226 Appendix D, first two HOTP values for this secret.
    assert_eq!(stdout_text(&pass(&["otp", "hotp-secret"])).trim(), "755224");
    assert_eq!(
        stdout_text(&pass(&["otp", "code", "hotp-secret"])).trim(),
        "287082"
    );

    let updated = pass(&["otp", "uri", "hotp-secret"]);
    assert!(stdout_text(&updated).contains("counter=2"));

    let ok = pass(&["otp", "validate", uri]);
    assert!(ok.status.success());
    let bad = pass(&["otp", "validate", "not-a-uri"]);
    assert!(!bad.status.success());
}

#[test]
fn otp_append_preserves_password_and_lf() {
    let fx = fixture();
    let _ = pass(&["init", &fx.fingerprint]);
    let _ = pass_stdin(&["insert", "-fe", "mail"], "hunter2\n");

    let uri = "otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example";
    let append = pass_stdin(&["otp", "append", "-e", "mail"], &format!("{uri}\r\n"));
    assert!(
        append.status.success(),
        "{}",
        String::from_utf8_lossy(&append.stderr)
    );

    let show = pass(&["show", "mail"]);
    assert_eq!(stdout_text(&show), format!("hunter2\n{uri}\n"));
    assert!(!show.stdout.contains(&b'\r'));
}

#[test]
fn edit_normalizes_crlf_from_editor() {
    let fx = fixture();
    let _ = pass(&["init", &fx.fingerprint]);
    let _ = pass_stdin(&["insert", "-fe", "edited"], "before\n");

    let editor = fx.root.join("fake-editor.cmd");
    fs::write(
        &editor,
        "@echo off\r\n> \"%~1\" (\r\n  echo after-edit\r\n  echo second-line\r\n)\r\n",
    )
    .unwrap();

    let output = Command::new(pass_bin())
        .args(["edit", "edited"])
        .env("GNUPGHOME", &fx.gnupg)
        .env("PASSWORD_STORE_DIR", &fx.store)
        .env("EDITOR", &editor)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let show = pass(&["show", "edited"]);
    assert_eq!(stdout_text(&show), "after-edit\nsecond-line\n");
    assert!(!show.stdout.contains(&b'\r'));
}

#[allow(dead_code)]
fn _keep(_: &Path) {}
