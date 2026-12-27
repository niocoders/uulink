use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const PRIVACY_LABEL: &str = "privacy-curtain";

/// 开启或关闭本地全屏隐私屏防窥遮罩
pub fn set_privacy_curtain(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    if enabled {
        if let Some(existing) = app.get_webview_window(PRIVACY_LABEL) {
            let _ = existing.show();
            let _ = existing.set_fullscreen(true);
            let _ = existing.set_always_on_top(true);
            return Ok(true);
        }
        let html = "data:text/html;charset=utf-8,%3Chtml%20style%3D%22background%3A%23000%3Bcolor%3A%23334155%3Bheight%3A100%25%3Bdisplay%3Aflex%3Balign-items%3Acenter%3Bjustify-content%3Acenter%3Bfont-family%3Asans-serif%3Buser-select%3Anone%22%3E%3Cdiv%20style%3D%22text-align%3Acenter%22%3E%3Ch2%20style%3D%22color%3A%2364748b%22%3E%F0%9F%95%B6%EF%B8%8F%20UULink%20%E9%9A%90%E7%A7%81%E9%98%B2%E7%AA%A5%E4%BF%9D%E6%8A%A4%E4%B8%AD%3C%2Fh2%3E%3Cp%20style%3D%22font-size%3A12px%22%3E%E6%AD%A3%E5%9C%A8%E8%BF%9C%E7%A8%8B%E5%8A%9E%E5%85%AC%EF%BC%8C%E6%9C%AC%E5%9C%B0%E7%94%BB%E9%9D%A2%E5%B7%B2%E9%9A%90%E8%97%8F%3C%2Fp%3E%3C%2Fdiv%3E%3C%2Fhtml%3E";
        let url = html
            .parse()
            .map_err(|e| format!("构造隐私屏页面失败: {e}"))?;
        let win = WebviewWindowBuilder::new(app, PRIVACY_LABEL, WebviewUrl::External(url))
            .title("UULink Privacy")
            .decorations(false)
            .fullscreen(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .build()
            .map_err(|e| format!("创建隐私屏窗口失败: {e}"))?;
        let _ = win.set_ignore_cursor_events(true);
        Ok(true)
    } else {
        if let Some(existing) = app.get_webview_window(PRIVACY_LABEL) {
            let _ = existing.close();
        }
        Ok(false)
    }
}
