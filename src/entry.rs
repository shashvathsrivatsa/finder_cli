use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ratatui::style::Color;

use crate::icons_data;

const FOLDER_ICON: char = '\u{F07B}';
const FOLDER_COLOR: Color = Color::Rgb(97, 175, 239);
const DEFAULT_FILE_ICON: char = '\u{F15B}';
const DEFAULT_FILE_COLOR: Color = Color::Rgb(0x6D, 0x80, 0x86);

static HIDDEN_PATHS: OnceLock<HashSet<PathBuf>> = OnceLock::new();

pub fn set_hidden_paths(paths: HashSet<PathBuf>) {
    let _ = HIDDEN_PATHS.set(paths);
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_executable: bool,
    pub is_ignored: bool,
}

pub fn dim(color: Color) -> Color {
    match color {
        Color::Rgb(r, g, b) => Color::Rgb(
            (r as u16 * 42 / 100) as u8,
            (g as u16 * 42 / 100) as u8,
            (b as u16 * 42 / 100) as u8,
        ),
        other => other,
    }
}

pub const IGNORED_NAME_COLOR: Color = Color::Rgb(88, 92, 99);

pub fn icon_for_name(name: &str) -> (char, Color) {
    if let Some(hit) = icons_data::by_filename(&name.to_lowercase()) {
        return hit;
    }
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if !ext.is_empty() {
        if let Some(hit) = icons_data::by_extension(ext) {
            return hit;
        }
        if let Some(hit) = icons_data::by_extension(&ext.to_lowercase()) {
            return hit;
        }
    }
    (DEFAULT_FILE_ICON, DEFAULT_FILE_COLOR)
}

pub fn icon_for_entry(entry: &Entry) -> (char, Color) {
    if entry.is_dir {
        return (FOLDER_ICON, FOLDER_COLOR);
    }
    icon_for_name(&entry.name)
}

pub fn group_label(ext: &str) -> &'static str {
    match ext {
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts"
        | "html" | "htm" | "css" | "scss" | "sass"
        | "py" | "pyi" | "go" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp"
        | "java" | "swift" | "kt" | "kts" | "rb" | "lua" | "sql"
        | "jac"
        | "wgsl" | "glsl" | "hlsl" | "frag" | "vert" | "comp"    => "Developer",
        "toml" | "yaml" | "yml" | "json" | "ini" | "cfg" | "conf" | "env"
        | "tf" | "tfvars" | "tfstate" | "gitignore" | "lock"      => "Config",
        "r" | "rmd" | "rdata" | "rds"                             => "R",
        "sh" | "bash" | "zsh" | "fish" | "vim" | "nix"            => "Scripts",
        "md" | "mdx" | "txt" | "csv" | "pdf" | "doc" | "docx"
        | "xls" | "xlsx" | "ppt" | "pptx"                         => "Documents",
        "o" | "d" | "rlib" | "rmeta" | "so" | "dylib" | "dll"
        | "a" | "wasm" | "pdb" | "map"                            => "Compiled",
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "tbz" | "tbz2"
        | "xz" | "txz" | "7z" | "rar" | "zst" | "zstd"
        | "lz" | "lzma" | "lz4" | "cab" | "iso" | "dmg"
        | "pkg" | "deb" | "rpm" | "apk" | "jar" | "war" | "ear"
        | "crx" | "xpi"                                           => "Compressed",
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "ico"
        | "webp" | "bmp" | "tiff" | "heic" | "heif" | "avif"      => "Images",
        "mp4" | "mov" | "avi" | "mkv" | "webm"                    => "Video",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a"             => "Audio",
        "epub"                                                     => "Books",
        "log"                                                      => "Logs",
        "ttf" | "otf" | "woff" | "woff2"                          => "Fonts",
        "pem" | "key" | "crt" | "cert" | "p12" | "pfx"
        | "ca-bundle"                                              => "Security",
        "har"                                                      => "Network",
        _                                                          => "Other",
    }
}

pub fn read_dir_entries(path: &Path) -> Vec<Entry> {
    let mut entries: Vec<Entry> = fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_string_lossy().into_owned();
            if name == ".DS_Store" {
                return None;
            }
            if let Some(hidden) = HIDDEN_PATHS.get() {
                if hidden.contains(&p) {
                    return None;
                }
            }
            let is_dir = p.is_dir();
            let is_executable = !is_dir
                && p.metadata()
                    .map(|m| m.file_type().is_file() && m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false);
            Some(Entry { name, path: p, is_dir, is_executable, is_ignored: false })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    mark_ignored(path, &mut entries);
    entries
}

fn mark_ignored(dir: &Path, entries: &mut [Entry]) {
    use std::io::Write;
    use std::process::{Command, Stdio};

    if entries.is_empty() {
        return;
    }

    let mut child = match Command::new("git")
        .args(["-C"])
        .arg(dir)
        .args(["check-ignore", "--stdin", "-z"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return,
    };

    if let Some(mut stdin) = child.stdin.take() {
        let mut buf = Vec::new();
        for e in entries.iter() {
            buf.extend_from_slice(e.path.as_os_str().as_encoded_bytes());
            buf.push(0);
        }
        let _ = stdin.write_all(&buf);
    }

    let Ok(out) = child.wait_with_output() else { return };

    let ignored: HashSet<&[u8]> = out
        .stdout
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .collect();
    if ignored.is_empty() {
        return;
    }
    for e in entries.iter_mut() {
        if ignored.contains(e.path.as_os_str().as_encoded_bytes()) {
            e.is_ignored = true;
        }
    }
}
