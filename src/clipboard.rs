use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Debug)]
enum ClipboardBackend {
    Pbcopy,   // macOS
    WlCopy,   // Wayland
    Xclip,    // X11
    Xsel,     // X11 fallback
    Internal, // no system clipboard available
}

pub struct Clipboard {
    backend: ClipboardBackend,
    internal: String,
    internal_fragments: Option<Vec<String>>,
}

pub struct ClipboardPaste {
    pub text: String,
    pub fragments: Option<Vec<String>>,
}

impl Clipboard {
    fn fragments_for_text(&self, text: &str) -> Option<Vec<String>> {
        if text == self.internal {
            self.internal_fragments.clone()
        } else {
            None
        }
    }

    fn paste_contents_for_text(&self, text: String) -> ClipboardPaste {
        ClipboardPaste {
            fragments: self.fragments_for_text(&text),
            text,
        }
    }

    pub fn detect() -> Self {
        let backend = if cfg!(target_os = "macos") {
            if command_exists("pbcopy") {
                ClipboardBackend::Pbcopy
            } else {
                ClipboardBackend::Internal
            }
        } else {
            // Linux
            if std::env::var("WAYLAND_DISPLAY").is_ok() && command_exists("wl-copy") {
                ClipboardBackend::WlCopy
            } else if command_exists("xclip") {
                ClipboardBackend::Xclip
            } else if command_exists("xsel") {
                ClipboardBackend::Xsel
            } else {
                ClipboardBackend::Internal
            }
        };
        Self {
            backend,
            internal: String::new(),
            internal_fragments: None,
        }
    }

    /// Copy to the system clipboard. The internal copy is updated first, so
    /// an `Err` means only that other applications will not see the text.
    pub fn copy(&mut self, text: &str) -> Result<(), String> {
        self.internal = text.to_string();
        self.internal_fragments = None;
        self.send_to_backend(text)
    }

    pub fn copy_multi(&mut self, fragments: &[String]) -> Result<(), String> {
        let text = fragments.join("\n");
        self.internal = text.clone();
        self.internal_fragments = Some(fragments.to_vec());
        self.send_to_backend(&text)
    }

    fn send_to_backend(&self, text: &str) -> Result<(), String> {
        match &self.backend {
            ClipboardBackend::Pbcopy => pipe_to_command("pbcopy", &[], text),
            ClipboardBackend::WlCopy => pipe_to_command("wl-copy", &[], text),
            ClipboardBackend::Xclip => pipe_to_command("xclip", &["-selection", "clipboard"], text),
            ClipboardBackend::Xsel => pipe_to_command("xsel", &["--clipboard", "--input"], text),
            ClipboardBackend::Internal => Ok(()),
        }
    }

    /// Read the system clipboard. `Err` means the clipboard program could not
    /// be run, which is different from an empty clipboard (`Ok("")`).
    pub fn paste(&self) -> Result<String, String> {
        match &self.backend {
            ClipboardBackend::Pbcopy => read_from_command("pbpaste", &[]),
            ClipboardBackend::WlCopy => read_from_command("wl-paste", &["-n"]),
            ClipboardBackend::Xclip => {
                read_from_command("xclip", &["-selection", "clipboard", "-o"])
            }
            ClipboardBackend::Xsel => read_from_command("xsel", &["--clipboard", "--output"]),
            ClipboardBackend::Internal => Ok(self.internal.clone()),
        }
    }

    pub fn paste_contents(&self) -> Result<ClipboardPaste, String> {
        match &self.backend {
            ClipboardBackend::Internal => Ok(ClipboardPaste {
                text: self.internal.clone(),
                fragments: self.internal_fragments.clone(),
            }),
            _ => Ok(self.paste_contents_for_text(self.paste()?)),
        }
    }
}

fn command_exists(name: &str) -> bool {
    use rustix::fs::{Access, AtFlags, CWD, accessat};
    use std::path::Path;

    let executable = |path: &Path| {
        path.is_file() && accessat(CWD, path, Access::EXEC_OK, AtFlags::EACCESS).is_ok()
    };
    if name.is_empty() || name.as_bytes().contains(&0) {
        return false;
    }
    if name.contains('/') {
        return executable(Path::new(name));
    }
    std::env::var_os("PATH").is_some_and(|search| {
        std::env::split_paths(&search).any(|dir| executable(&dir.join(name)))
    })
}

fn pipe_to_command(cmd: &str, args: &[&str], input: &str) -> Result<(), String> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{cmd}: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input.as_bytes())
            .map_err(|e| format!("{cmd}: {e}"))?;
    }
    let status = child.wait().map_err(|e| format!("{cmd}: {e}"))?;
    if !status.success() {
        return Err(format!("{cmd} exited with {status}"));
    }
    Ok(())
}

/// A non-zero exit with no output is how several clipboard tools report an
/// empty clipboard, so only a failure to run the command is an error.
fn read_from_command(cmd: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(cmd)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

#[cfg(test)]
impl Clipboard {
    pub(crate) fn internal_only() -> Self {
        Self {
            backend: ClipboardBackend::Internal,
            internal: String::new(),
            internal_fragments: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_backend_for_test(backend: &str) -> Self {
        let backend = match backend {
            "pbcopy" => ClipboardBackend::Pbcopy,
            "wl-copy" => ClipboardBackend::WlCopy,
            "xclip" => ClipboardBackend::Xclip,
            "xsel" => ClipboardBackend::Xsel,
            _ => ClipboardBackend::Internal,
        };
        Self {
            backend,
            internal: String::new(),
            internal_fragments: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn paste_contents_from_text_for_test(&self, text: &str) -> ClipboardPaste {
        self.paste_contents_for_text(text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn test_detect_clipboard_without_which() {
        use std::ffi::OsString;
        use std::fs;
        use std::os::unix::ffi::OsStringExt;
        use std::os::unix::fs::{PermissionsExt, symlink};
        use std::path::{Path, PathBuf};

        if let Ok(expected) = std::env::var("E_TEST_CLIPBOARD_BACKEND") {
            assert_eq!(format!("{:?}", Clipboard::detect().backend), expected);
            assert!(!command_exists(""));
            assert!(!command_exists("invalid\0path"));
            return;
        }

        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        fn executable(path: PathBuf, mode: u32) {
            fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        }

        let fixture = Fixture(std::env::temp_dir().join(format!(
            "e-clipboard-path-{}", std::process::id()
        )));
        fs::create_dir(&fixture.0).unwrap();
        let first = fixture.0.join(OsString::from_vec(b"first-\xff".to_vec()));
        let second = fixture.0.join("second");
        let empty = fixture.0.join("empty");
        for dir in [&first, &second, &empty] {
            fs::create_dir(dir).unwrap();
            assert!(!dir.join("which").exists());
        }
        fs::create_dir(first.join("xclip")).unwrap();
        symlink("missing", first.join("xsel")).unwrap();
        executable(first.join("wl-copy"), 0o644);
        executable(second.join("xclip"), 0o755);
        executable(fixture.0.join("xsel"), 0o755);

        let check = |path: Option<OsString>, wayland: bool, expected: &str| {
            let mut cmd = Command::new(std::env::current_exe().unwrap());
            cmd.args(["--exact", "clipboard::tests::test_detect_clipboard_without_which"])
                .env_clear()
                .env("E_TEST_CLIPBOARD_BACKEND", expected)
                .current_dir(&fixture.0);
            if let Some(path) = path {
                cmd.env("PATH", path);
            }
            if wayland {
                cmd.env("WAYLAND_DISPLAY", "wayland-fixture");
            }
            let output = cmd.output().unwrap();
            assert!(output.status.success(), "{expected}: {}\n{}",
                String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        };
        let both = std::env::join_paths([&first, &second]).unwrap();
        check(Some(both.clone()), true, "Xclip");
        executable(second.join("wl-copy-real"), 0o755);
        symlink("wl-copy-real", second.join("wl-copy")).unwrap();
        check(Some(both.clone()), true, "WlCopy");
        check(Some(both), false, "Xclip");
        check(Some(std::env::join_paths([first.as_path(), Path::new("")]).unwrap()), false, "Xsel");
        check(Some(empty.into_os_string()), true, "Internal");
        check(None, false, "Internal");
    }

    #[test]
    fn test_internal_copy_paste() {
        let mut clip = Clipboard::internal_only();
        clip.copy("hello world").unwrap();
        assert_eq!(clip.paste().unwrap(), "hello world");
    }

    #[test]
    fn test_internal_overwrite() {
        let mut clip = Clipboard::internal_only();
        clip.copy("first").unwrap();
        clip.copy("second").unwrap();
        assert_eq!(clip.paste().unwrap(), "second");
    }

    #[test]
    fn test_internal_empty() {
        let clip = Clipboard::internal_only();
        assert_eq!(clip.paste().unwrap(), "");
    }

    #[test]
    fn test_internal_multiline() {
        let mut clip = Clipboard::internal_only();
        clip.copy("line1\nline2\nline3").unwrap();
        assert_eq!(clip.paste().unwrap(), "line1\nline2\nline3");
    }

    #[test]
    fn test_external_paste_contents_reuses_fragments_when_text_matches() {
        let mut clip = Clipboard::with_backend_for_test("pbcopy");
        // The backend program may be absent on the test host; only the
        // internal fragments matter here.
        let _ = clip.copy_multi(&["hello".to_string(), "world".to_string()]);
        let contents = clip.paste_contents_from_text_for_test("hello\nworld");
        assert_eq!(contents.text, "hello\nworld");
        assert_eq!(
            contents.fragments,
            Some(vec!["hello".to_string(), "world".to_string()])
        );
    }

    #[test]
    fn test_external_paste_contents_drops_fragments_when_text_differs() {
        let mut clip = Clipboard::with_backend_for_test("pbcopy");
        // The backend program may be absent on the test host; only the
        // internal fragments matter here.
        let _ = clip.copy_multi(&["hello".to_string(), "world".to_string()]);
        let contents = clip.paste_contents_from_text_for_test("other");
        assert_eq!(contents.text, "other");
        assert_eq!(contents.fragments, None);
    }
}
