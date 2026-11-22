use image::{self, RgbaImage};
use xcap::Monitor;

pub struct ScreenCaptureBackend;

impl ScreenCaptureBackend {
    pub fn new() -> Self {
        Self
    }

    pub fn capture_region(&self, x: i32, y: i32, w: i32, h: i32) -> Result<(Vec<u8>, i32, i32), String> {
        println!("[ScreenCaptureBackend] Capturing region: x={}, y={}, w={}, h={}", x, y, w, h);
        if w <= 0 || h <= 0 {
            return Err("Invalid capture region dimensions.".to_string());
        }

        let monitors = Monitor::all().map_err(|e| e.to_string())?;
        if monitors.is_empty() {
            return Err("No monitors found.".to_string());
        }

        let monitor = monitors
            .iter()
            .find(|m| Self::contains(m, x, y))
            .unwrap_or(&monitors[0]);

        let img: RgbaImage = monitor.capture_image().map_err(|e| e.to_string())?;
        let mx = monitor.x().unwrap_or(0) as i32;
        let my = monitor.y().unwrap_or(0) as i32;
        let mw = monitor.width().unwrap_or(0) as i32;
        let mh = monitor.height().unwrap_or(0) as i32;

        let crop_x = (x - mx).max(0) as u32;
        let crop_y = (y - my).max(0) as u32;
        let crop_w = (w as u32).min(((mw - crop_x as i32).max(0)) as u32).max(1);
        let crop_h = (h as u32).min(((mh - crop_y as i32).max(0)) as u32).max(1);

        let mut cropped = RgbaImage::new(crop_w, crop_h);
        for row in 0..crop_h {
            let y_global = crop_y + row;
            let row_start = ((y_global * img.width() + crop_x) * 4) as usize;
            let row_end = row_start + (crop_w as usize) * 4;
            let src: &[u8] = &img.as_raw()[row_start..row_end];
            let dst_start = row as usize * (crop_w as usize) * 4;
            cropped.as_mut()[dst_start..dst_start + src.len()].copy_from_slice(src);
        }

        Ok((cropped.into_raw(), w, h))
    }

    pub fn capture_fullscreen(&self) -> Result<(Vec<u8>, i32, i32), String> {
        println!("[ScreenCaptureBackend] Capturing fullscreen");
        let monitors = Monitor::all().map_err(|e| e.to_string())?;
        if monitors.is_empty() {
            return Err("No monitors found.".to_string());
        }
        let monitor = monitors
            .iter()
            .find(|m| m.is_primary().unwrap_or(false))
            .unwrap_or(&monitors[0]);
        let img: RgbaImage = monitor.capture_image().map_err(|e| e.to_string())?;
        let width = img.width() as i32;
        let height = img.height() as i32;
        Ok((img.into_raw(), width, height))
    }

    fn contains(m: &Monitor, x: i32, y: i32) -> bool {
        let mx = m.x().unwrap_or(0) as i32;
        let my = m.y().unwrap_or(0) as i32;
        let mw = m.width().unwrap_or(0) as i32;
        let mh = m.height().unwrap_or(0) as i32;
        x >= mx && x < mx + mw && y >= my && y < my + mh
    }
}
