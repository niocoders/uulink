use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

fn resolve_dir(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed == "." {
        return dirs::desktop_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
    }
    PathBuf::from(trimmed)
}

pub fn list_dir(path_str: &str) -> (String, Vec<FileEntry>) {
    let dir = resolve_dir(path_str);
    let display_path = dir.to_string_lossy().to_string();
    let mut items = Vec::new();

    if let Some(parent) = dir.parent() {
        items.push(FileEntry {
            name: ".. (上级目录)".to_string(),
            path: parent.to_string_lossy().to_string(),
            is_dir: true,
            size: 0,
        });
    }

    if let Ok(entries) = fs::read_dir(&dir) {
        let mut raw: Vec<FileEntry> = entries
            .flatten()
            .filter_map(|e| {
                let meta = e.metadata().ok()?;
                Some(FileEntry {
                    name: e.file_name().to_string_lossy().to_string(),
                    path: e.path().to_string_lossy().to_string(),
                    is_dir: meta.is_dir(),
                    size: if meta.is_dir() { 0 } else { meta.len() },
                })
            })
            .collect();
        raw.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
        items.extend(raw.into_iter().take(200));
    }

    (display_path, items)
}

pub fn write_file_b64(dir_str: &str, name: &str, b64: &str) -> Result<String, String> {
    let dir = resolve_dir(dir_str);
    let safe_name = Path::new(name)
        .file_name()
        .ok_or_else(|| "非法文件名".to_string())?;
    let bytes = STANDARD
        .decode(b64)
        .map_err(|e| format!("Base64 解码失败: {e}"))?;
    let target = dir.join(safe_name);
    fs::write(&target, bytes).map_err(|e| format!("写入文件失败: {e}"))?;
    Ok(target.to_string_lossy().to_string())
}

pub fn read_file_b64(path_str: &str) -> Result<(String, String), String> {
    let p = Path::new(path_str);
    let meta = fs::metadata(p).map_err(|e| format!("读取文件信息失败: {e}"))?;
    if meta.len() > 25 * 1024 * 1024 {
        return Err("单文件直接拉取上限 25MB（大文件建议通过 MSTSC 磁盘映射传输）".to_string());
    }
    let bytes = fs::read(p).map_err(|e| format!("读取文件失败: {e}"))?;
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "download.bin".to_string());
    Ok((name, STANDARD.encode(bytes)))
}
