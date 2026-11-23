use crate::coords;
use image::{self, RgbaImage};
use xcap::Monitor;

#[cfg(target_os = "linux")]
use libwayshot::{LogicalRegion, WayshotConnection};

pub struct ScreenCaptureBackend;

impl ScreenCaptureBackend {
    pub fn new() -> Self {
        Self
    }

    /// Helper to detect if we are actively running inside a Wayland session on Linux
    #[cfg(target_os = "linux")]
    fn is_wayland() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE")
                .map(|v| v.eq_ignore_ascii_case("wayland"))
                .unwrap_or(false)
    }

    /// Captures a screen region expressed in **logical** overlay coordinates and
    /// returns the frame in **logical** coordinates.
    pub fn capture_region(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> Result<(Vec<u8>, i32, i32), String> {
        println!(
            "[ScreenCaptureBackend] Capturing region: x={}, y={}, w={}, h={}",
            x, y, w, h
        );
        if w <= 0 || h <= 0 {
            return Err("Invalid capture region dimensions.".to_string());
        }

        #[cfg(target_os = "linux")]
        if Self::is_wayland() {
            // libwayshot natively consumes logical regions and yields logical frames.
            return self.capture_region_wayland(x, y, w, h);
        }

        // Physical pixel backends (xcap) require logical -> physical translation
        // using the scale factor of the monitor the region belongs to.
        let scale = self.scale_of_point(x, y);
        let (px, py, pw, ph) =
            coords::logical_to_physical(x as f64, y as f64, w as f64, h as f64, scale);
        let (data, fw, fh) = self.capture_region_physical(px as i32, py as i32, pw as i32, ph as i32)?;
        let (frame_data, frame_w, frame_h) = Self::physical_to_logical_frame(&data, fw, fh, scale)?;
        Ok((frame_data, frame_w, frame_h))
    }

    pub fn capture_fullscreen(&self) -> Result<(Vec<u8>, i32, i32), String> {
        println!("[ScreenCaptureBackend] Capturing fullscreen");

        #[cfg(target_os = "linux")]
        if Self::is_wayland() {
            return self.capture_fullscreen_wayland();
        }

        let scale = self.primary_monitor_scale();
        let (data, fw, fh) = self.capture_fullscreen_physical()?;
        let (frame_data, frame_w, frame_h) = Self::physical_to_logical_frame(&data, fw, fh, scale)?;
        Ok((frame_data, frame_w, frame_h))
    }

    // ==========================================
    // Wayland Implementation (libwayshot)
    // ==========================================

    #[cfg(target_os = "linux")]
    fn capture_region_wayland(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> Result<(Vec<u8>, i32, i32), String> {
        use libwayshot::{Size, region::{Position, Region}};

        let conn = WayshotConnection::new().map_err(|e| format!("Wayshot init failed: {}", e))?;

        let region = LogicalRegion {
            inner: Region {
                position: Position { x: x, y: y },
                size: Size {
                    width: w as u32,
                    height: h as u32,
                },
            },
        };

        // false = do not draw cursor (change to true if you want the cursor captured)
        let dynamic_img = conn
            .screenshot(region, false)
            .map_err(|e| format!("Wayshot region capture failed: {}", e))?;

        let rgba_img = dynamic_img.to_rgba8();
        let fw = rgba_img.width() as i32;
        let fh = rgba_img.height() as i32;
        // libwayshot frame buffers are physical pixel buffers; normalize to logical.
        let scale = if w > 0 { fw as f64 / w as f64 } else { 1.0 };
        let (frame_data, frame_w, frame_h) = Self::physical_to_logical_frame(&rgba_img.into_raw(), fw, fh, scale)?;
        Ok((frame_data, frame_w, frame_h))
    }

    #[cfg(target_os = "linux")]
    fn capture_fullscreen_wayland(&self) -> Result<(Vec<u8>, i32, i32), String> {
        let conn = WayshotConnection::new().map_err(|e| format!("Wayshot init failed: {}", e))?;

        // Captures all outputs combined into a single image
        let dynamic_img = conn
            .screenshot_all(false)
            .map_err(|e| format!("Wayshot fullscreen capture failed: {}", e))?;

        let rgba_img = dynamic_img.to_rgba8();
        let fw = rgba_img.width() as i32;
        let fh = rgba_img.height() as i32;
        let scale = crate::coords::display_scale_factor();
        Self::save_debug_image(&rgba_img);
        let (frame_data, frame_w, frame_h) = Self::physical_to_logical_frame(&rgba_img.into_raw(), fw, fh, scale)?;

        Ok((frame_data, frame_w, frame_h))
    }

    // ==========================================
    // Cross-Platform / X11 Implementation (xcap)
    // ==========================================

    /// Captures a **physical** pixel region (coordinates in physical pixels).
    fn capture_region_physical(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> Result<(Vec<u8>, i32, i32), String> {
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

        Ok((cropped.into_raw(), crop_w as i32, crop_h as i32))
    }

    fn capture_fullscreen_physical(&self) -> Result<(Vec<u8>, i32, i32), String> {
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

        Self::save_debug_image(&img);

        Ok((img.into_raw(), width, height))
    }

    /// Resolves the scale factor of the monitor containing the point (used for
    /// logical -> physical frame translations).
    fn scale_of_point(&self, x: i32, y: i32) -> f64 {
        let monitors = Monitor::all().map_err(|e| e.to_string()).unwrap_or_default();
        if monitors.is_empty() {
            return crate::coords::FALLBACK_SCALE_FACTOR;
        }
        let monitor = monitors
            .iter()
            .find(|m| Self::contains(m, x, y))
            .unwrap_or(&monitors[0]);
        monitor
            .scale_factor()
            .map(|s| s as f64)
            .unwrap_or(crate::coords::FALLBACK_SCALE_FACTOR)
    }

    /// Resolves the scale factor of the primary monitor (used for fullscreen captures).
    fn primary_monitor_scale(&self) -> f64 {
        let monitors = Monitor::all().map_err(|e| e.to_string()).unwrap_or_default();
        if monitors.is_empty() {
            return crate::coords::FALLBACK_SCALE_FACTOR;
        }
        let monitor = monitors
            .iter()
            .find(|m| m.is_primary().unwrap_or(false))
            .unwrap_or(&monitors[0]);
        monitor
            .scale_factor()
            .map(|s| s as f64)
            .unwrap_or(crate::coords::FALLBACK_SCALE_FACTOR)
    }

    /// Converts a physical frame buffer back into logical (overlay space) frame
    /// coordinates by applying the inverse of the logical -> physical scale.
    fn physical_to_logical_frame(
        data: &[u8],
        physical_w: i32,
        physical_h: i32,
        scale: f64,
    ) -> Result<(Vec<u8>, i32, i32), String> {
        let (_, _, logical_w, logical_h) =
            coords::physical_to_logical(0.0, 0.0, physical_w as f64, physical_h as f64, scale);
        let lw = (logical_w.round() as u32).max(1);
        let lh = (logical_h.round() as u32).max(1);

        if (scale - 1.0).abs() < f64::EPSILON {
            // Logical and physical frame spaces coincide when scale factor is 1.
            return Ok((data.to_vec(), lw as i32, lh as i32));
        }

        let rgba = image::RgbaImage::from_raw(
            physical_w.max(1) as u32,
            physical_h.max(1) as u32,
            data.to_vec(),
        )
        .ok_or_else(|| "Invalid physical frame buffer".to_string())?;
        let resized = image::DynamicImage::ImageRgba8(rgba).resize(
            lw,
            lh,
            image::imageops::FilterType::Lanczos3,
        );
        Ok((resized.to_rgba8().into_raw(), lw as i32, lh as i32))
    }

    // ==========================================
    // Helpers
    // ==========================================

    fn save_debug_image(img: &RgbaImage) {
        use std::fs;
        use std::path::Path;
        let out_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ocr_debug");
        fs::create_dir_all(&out_dir).expect("Failed to create target/ocr_debug directory");
        let out_path = out_dir.join("fullscreen.png");
        img.save(&out_path)
            .unwrap_or_else(|e| panic!("Failed to save debug image {:?}: {}", out_path, e));
    }

    fn contains(m: &Monitor, x: i32, y: i32) -> bool {
        let mx = m.x().unwrap_or(0) as i32;
        let my = m.y().unwrap_or(0) as i32;
        let mw = m.width().unwrap_or(0) as i32;
        let mh = m.height().unwrap_or(0) as i32;
        x >= mx && x < mx + mw && y >= my && y < my + mh
    }
}
