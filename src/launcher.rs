use anyhow::Result;
use std::env;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

fn resolve_terminal() -> String {
    if let Ok(term) = env::var("TERMINAL") {
        if !term.is_empty() {
            return term;
        }
    }
    for candidate in ["foot", "alacritty", "kitty", "wezterm", "xterm"] {
        if Command::new("which")
            .arg(candidate)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return candidate.to_string();
        }
    }
    "xterm".to_string()
}

/// Spawn a command completely detached from launchkey using setsid() and null stdio.
pub fn spawn_detached(cmd_line: &str, in_terminal: bool) -> Result<()> {
    let full_cmd = if in_terminal {
        let term = resolve_terminal();
        format!("{term} -e sh -c {}", shell_escape(cmd_line))
    } else {
        cmd_line.to_string()
    };

    let mut cmd = Command::new("sh");
    cmd.arg("-c")
        .arg(&full_cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    // Safety: setsid() is async-signal-safe and detaches the child into a new session.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let _child = cmd.spawn()?;
    Ok(())
}

/// Copy text to the system clipboard (Wayland wl-copy, macOS pbcopy, or xclip).
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("pbcopy", &[]),
        ("xclip", &["-selection", "clipboard"]),
    ];

    for (bin, args) in candidates {
        if let Ok(mut child) = Command::new(bin)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
            return Ok(());
        }
    }
    Ok(())
}

fn shell_escape(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
