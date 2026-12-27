use image::codecs::jpeg::JpegEncoder;
use image::{imageops::FilterType, DynamicImage};
use serde::{Deserialize, Serialize};
use xcap::Monitor;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalMonitor {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
    pub x: i32,
    pub y: i32,
}

pub fn list_monitors() -> Vec<LocalMonitor> {
    match Monitor::all() {
        Ok(monitors) => monitors
            .into_iter()
            .enumerate()
            .map(|(idx, m)| LocalMonitor {
                id: idx as u32,
                name: format!("显示器 {}", idx + 1),
                width: m.width(),
                height: m.height(),
                is_primary: m.is_primary(),
                x: m.x(),
                y: m.y(),
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// 捕获指定显示器画面并编码为高速 JPEG 字节流
pub fn capture_jpeg(monitor_idx: usize, quality: u8, scale: f32) -> Result<Vec<u8>, String> {
    let monitors = Monitor::all().map_err(|e| format!("枚举显示器失败: {e}"))?;
    if monitors.is_empty() {
        return Err("未检测到可用显示器（无头主机请安装虚拟屏驱动 VDD）".to_string());
    }
    let idx = monitor_idx.min(monitors.len() - 1);
    let rgba = monitors[idx]
        .capture_image()
        .map_err(|e| format!("抓帧失败: {e}"))?;

    let mut dyn_img = DynamicImage::ImageRgba8(rgba);
    if scale > 0.2 && scale < 0.99 {
        let nw = ((dyn_img.width() as f32) * scale).round().max(320.0) as u32;
        let nh = ((dyn_img.height() as f32) * scale).round().max(240.0) as u32;
        dyn_img = dyn_img.resize(nw, nh, FilterType::Triangle);
    }

    let rgb = dyn_img.to_rgb8();
    let mut out = Vec::with_capacity(128 * 1024);
    let mut encoder = JpegEncoder::new_with_quality(&mut out, quality.clamp(35, 96));
    encoder
        .encode_image(&rgb)
        .map_err(|e| format!("JPEG 编码失败: {e}"))?;
    Ok(out)
}
