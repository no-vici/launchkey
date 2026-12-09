use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub keywords: Option<String>,
    pub exec: String,
    pub terminal: bool,
    pub icon: &'static str,
}

/// Collect all XDG application directories, including Flatpak exports.
fn application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Ok(xdg_data_home) = env::var("XDG_DATA_HOME") {
        dirs.push(PathBuf::from(xdg_data_home).join("applications"));
    } else if let Ok(home) = env::var("HOME") {
        dirs.push(PathBuf::from(&home).join(".local/share/applications"));
        dirs.push(PathBuf::from(&home).join(".local/share/flatpak/exports/share/applications"));
    }

    let xdg_data_dirs = env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".to_string());
    for dir in xdg_data_dirs.split(':').filter(|s| !s.is_empty()) {
        dirs.push(PathBuf::from(dir).join("applications"));
    }

    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    dirs
}

/// Strip XDG Exec= field codes (%u, %U, %f, %F, %i, %c, %k) and unescape %%.
pub fn clean_exec(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.peek().copied() {
                Some('u' | 'U' | 'f' | 'F' | 'i' | 'c' | 'k' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm') => {
                    chars.next();
                }
                Some('%') => {
                    chars.next();
                    out.push('%');
                }
                _ => out.push('%'),
            }
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

fn parse_desktop_file(path: &Path, id: String) -> Option<DesktopEntry> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_desktop_entry = false;
    let mut entry_type = None;
    let mut name = None;
    let mut generic_name = None;
    let mut keywords = None;
    let mut exec = None;
    let mut terminal = false;
    let mut no_display = false;
    let mut hidden = false;
    let mut categories = String::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "Type" => entry_type = Some(val.to_string()),
                "Name" if name.is_none() => name = Some(val.to_string()),
                "GenericName" if generic_name.is_none() => generic_name = Some(val.to_string()),
                "Keywords" if keywords.is_none() => keywords = Some(val.replace(';', " ")),
                "Exec" if exec.is_none() => exec = Some(clean_exec(val)),
                "Terminal" => terminal = val.eq_ignore_ascii_case("true"),
                "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
                "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
                "Categories" if categories.is_empty() => categories = val.to_string(),
                _ => {}
            }
        }
    }

    if no_display || hidden {
        return None;
    }
    if entry_type.as_deref() != Some("Application") {
        return None;
    }

    let name = name?;
    let icon = pick_icon(&name, &categories, terminal);

    Some(DesktopEntry {
        id,
        name,
        generic_name,
        keywords,
        exec: exec.filter(|e| !e.is_empty())?,
        terminal,
        icon,
    })
}

fn pick_icon(name: &str, categories: &str, terminal: bool) -> &'static str {
    let n = name.to_ascii_lowercase();
    if n.contains("firefox") {
        return "󰈹";
    }
    if n.contains("chrome") || n.contains("chromium") || n.contains("edge") || n.contains("zen") {
        return "󰖟";
    }
    if n.contains("foot") || n.contains("wezterm") || n.contains("alacritty") || n.contains("kitty") {
        return "";
    }
    if n.contains("foliokey") || n.contains("sioyek") || n.contains("zathura") || n.contains("pdf") {
        return "󰈦";
    }
    if n.contains("dirkey") || n.contains("pcmanfm") || n.contains("thunar") || n.contains("files") {
        return "󰉋";
    }
    if n.contains("notekey") || n.contains("xournal") || n.contains("obsidian") {
        return "󰎞";
    }
    if n.contains("clipkey") {
        return "󰅌";
    }
    if n.contains("pavucontrol") || n.contains("volume") {
        return "󰕾";
    }

    let c = categories.to_ascii_lowercase();
    if c.contains("webbrowser") {
        "󰖟"
    } else if c.contains("terminalemulator") || terminal {
        ""
    } else if c.contains("filemanager") {
        "󰉋"
    } else if c.contains("development") || c.contains("ide") || c.contains("texteditor") {
        "󰨞"
    } else if c.contains("office") || c.contains("viewer") {
        "󰈙"
    } else if c.contains("graphics") {
        "󰏘"
    } else if c.contains("audiovideo") || c.contains("audio") || c.contains("video") {
        "󰎈"
    } else if c.contains("network") {
        "󰖩"
    } else if c.contains("settings") {
        ""
    } else if c.contains("system") {
        "󰒓"
    } else if c.contains("game") {
        "󰊴"
    } else {
        "󰣆"
    }
}

/// Scan XDG directories for visible .desktop application entries.
pub fn scan_desktop_entries() -> Vec<DesktopEntry> {
    let mut entries = Vec::new();
    let mut seen_ids = HashSet::new();

    for dir in application_dirs() {
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        for item in read_dir.flatten() {
            let path = item.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let id = file_name.to_string();
            if !seen_ids.insert(id.clone()) {
                continue;
            }
            if let Some(entry) = parse_desktop_file(&path, id) {
                entries.push(entry);
            }
        }
    }

    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    entries
}

#[cfg(test)]
mod tests {
    use super::clean_exec;

    #[test]
    fn clean_exec_strips_field_codes_and_preserves_quotes() {
        assert_eq!(
            clean_exec(r#""/usr/bin/my app" --flag %u"#),
            r#""/usr/bin/my app" --flag"#
        );
        assert_eq!(clean_exec("firefox %U"), "firefox");
        assert_eq!(clean_exec("echo 100%% %f"), "echo 100%");
    }
}
