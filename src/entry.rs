use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use devicons::FileIcon;
use ratatui::style::Color;

const FOLDER_ICON: char = '\u{F07B}';
const FOLDER_COLOR: Color = Color::Rgb(97, 175, 239);

fn parse_hex(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 {
        return Color::Rgb(180, 180, 180);
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(180);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(180);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(180);
    Color::Rgb(r, g, b)
}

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
}

pub fn icon_for_name(name: &str) -> (char, Color) {
    let fi = FileIcon::from(name);
    (fi.icon, parse_hex(fi.color))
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
            Some(Entry { name, path: p, is_dir, is_executable })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}
