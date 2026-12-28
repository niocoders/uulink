use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf, Component};

const MAX_FILE_BYTES: usize = 25 * 1024 * 1024;
const MAX_ENCODED_BYTES: usize = ((MAX_FILE_BYTES + 2) / 3) * 4;
#[derive(Debug, Serialize)]
pub struct FileEntry {pub name: String,pub path: String,pub is_dir: bool,pub size: u64}

fn shared_root() -> Result<PathBuf, String> {
    let base = dirs::download_dir().or_else(dirs::home_dir).ok_or_else(|| "无法确定本机共享目录".to_string())?;
    let root = base.join("UULink Transfers");
    fs::create_dir_all(&root).map_err(|e| format!("创建共享目录失败: {e}"))?;
    root.canonicalize().map_err(|e| format!("共享目录不可访问: {e}"))
}
fn scoped_path(root: &Path, input: &str) -> Result<PathBuf, String> {
    let p = if input.trim().is_empty() || input.trim() == "." {root.to_path_buf()} else {
        let p = Path::new(input.trim());
        if p.is_absolute() {p.to_path_buf()} else {root.join(p)}
    };
    let p = p.canonicalize().map_err(|e| format!("路径不可访问: {e}"))?;
    if !p.starts_with(root) {return Err("仅允许访问 UULink Transfers 共享目录".into());}
    Ok(p)
}
fn simple_filename(name: &str) -> Result<&std::ffi::OsStr, String> {
    let mut parts = Path::new(name).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(n)), None) if !name.contains('/') && !name.contains('\\') && !name.contains(':') => Ok(n),
        _ => Err("非法文件名".into()),
    }
}
pub fn list_dir(path_str: &str) -> (String, Vec<FileEntry>) {
    let Ok(root) = shared_root() else {return ("共享目录不可访问".into(), vec![]);};
    let dir = scoped_path(&root,path_str).unwrap_or_else(|_|root.clone());
    let display=dir.to_string_lossy().into_owned();
    let mut items=Vec::new();
    if dir!=root {
        if let Some(parent)=dir.parent().filter(|p|p.starts_with(&root)){
            items.push(FileEntry{name:".. (上级目录)".into(),path:parent.to_string_lossy().into_owned(),is_dir:true,size:0});
        }
    }
    if let Ok(entries)=fs::read_dir(&dir){
        let mut raw:Vec<FileEntry>=entries.flatten().take(2000).filter_map(|e|{
            let resolved=e.path().canonicalize().ok()?;
            if !resolved.starts_with(&root)||e.file_type().ok()?.is_symlink(){return None;}
            let meta=e.metadata().ok()?;
            if !(meta.is_file()||meta.is_dir()){return None;}
            Some(FileEntry{name:e.file_name().to_string_lossy().into_owned(),path:resolved.to_string_lossy().into_owned(),is_dir:meta.is_dir(),size:if meta.is_dir(){0}else{meta.len()}})
        }).collect();
        raw.sort_by(|a,b|b.is_dir.cmp(&a.is_dir).then_with(||a.name.cmp(&b.name)));
        items.extend(raw.into_iter().take(200));
    }
    (display,items)
}
pub fn write_file_b64(dir_str:&str,name:&str,b64:&str)->Result<String,String>{
    if b64.len()>MAX_ENCODED_BYTES{return Err("单文件上传上限 25 MiB".into());}
    let root=shared_root()?;
    let dir=scoped_path(&root,dir_str)?;
    let safe_name=simple_filename(name)?;
    let bytes=STANDARD.decode(b64).map_err(|e|format!("Base64 解码失败: {e}"))?;
    if bytes.len()>MAX_FILE_BYTES{return Err("单文件上传上限 25 MiB".into());}
    let target=dir.join(safe_name);
    let mut file=OpenOptions::new().write(true).create_new(true).open(&target).map_err(|e|format!("无法建立文件（不会覆盖已有文件）: {e}"))?;
    if let Err(e)=file.write_all(&bytes){drop(file);let _=fs::remove_file(&target);return Err(format!("写入失败: {e}"))}
    Ok(target.to_string_lossy().into_owned())
}
pub fn read_file_b64(path_str:&str)->Result<(String,String),String>{
    let root=shared_root()?;let p=scoped_path(&root,path_str)?;
    let file=fs::File::open(&p).map_err(|e|format!("文件不可访问: {e}"))?;
    let info=file.metadata().map_err(|e|format!("读取文件信息失败: {e}"))?;
    if !info.is_file()||info.len()>MAX_FILE_BYTES as u64{return Err("仅支持共享目录中不超过 25 MiB 的普通文件".into());}
    let mut bytes=Vec::new();
    file.take((MAX_FILE_BYTES+1) as u64).read_to_end(&mut bytes).map_err(|e|format!("读取文件失败: {e}"))?;
    if bytes.len()>MAX_FILE_BYTES{return Err("文件超过 25 MiB".into());}
    let name=p.file_name().map(|v|v.to_string_lossy().into_owned()).unwrap_or_else(||"download.bin".into());
    Ok((name,STANDARD.encode(bytes)))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn filename_is_single_component(){
        assert!(simple_filename("report.txt").is_ok());
        for name in ["../secret","/tmp/file","a/b","a\\b","C:drive","..",""]{assert!(simple_filename(name).is_err());}
    }
}
