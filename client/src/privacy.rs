use tauri::{AppHandle,Manager};
/// The old WebView overlay did not provide a verified OS-level privacy display.
/// Never enable concealment remotely; close a legacy overlay if present.
pub fn set_privacy_curtain(app:&AppHandle,enabled:bool)->Result<bool,String>{
    if let Some(existing)=app.get_webview_window("privacy-curtain"){let _=existing.close();}
    if enabled{return Err("隐私屏当前未通过真实系统显示隔离验证，已禁用".into())}
    Ok(false)
}
