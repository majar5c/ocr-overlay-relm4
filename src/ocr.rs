use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Instant;

use image::{DynamicImage, RgbImage};
use oar_ocr::oarocr::{OAROCRBuilder, PpOcrV6Size, OAROCR};
use oar_ocr::processors::BoundingBox;

use crate::config::AppConfig;
use crate::models::{OcrBoundingBox, OcrEngineOutput};

pub enum OcrRequest {
    ProcessImage {
        image_data: Vec<u8>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        reply_to: Sender<OcrEngineOutput>,
    },
    UpdateConfig(AppConfig),
    Shutdown,
}

pub struct PaddleOcrEngine {
    sender: Sender<OcrRequest>,
}

fn create_ocr_engine() -> Result<OAROCR, String> {
    // PaddleOCR v6 text detection + recognition pipeline (DBNet + PP-OCRv6 rec).
    // With the `auto-download` feature enabled, the bare registry model names
    // (e.g. "pp-ocrv6_small_det.onnx") are resolved and cached automatically.
    let ocr = OAROCRBuilder::pp_ocrv6(PpOcrV6Size::Small)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(ocr)
}

impl PaddleOcrEngine {
    pub fn new(config: AppConfig) -> Self {
        let (sender, receiver): (Sender<OcrRequest>, Receiver<OcrRequest>) = channel();

        thread::spawn(move || {
            let ocr = match create_ocr_engine() {
                Ok(e) => e,
                Err(e) => {
                    println!(
                        "[PaddleOcrEngine] Failed to initialize PaddleOCR engine: {}",
                        e
                    );
                    return;
                }
            };

            let mut current_config = config;
            println!(
                "[PaddleOcrEngine] Background worker started with PaddleOCR engine (PP-OCRv6)."
            );

            while let Ok(req) = receiver.recv() {
                match req {
                    OcrRequest::ProcessImage {
                        image_data,
                        x,
                        y,
                        width,
                        height,
                        reply_to,
                    } => {
                        let start = Instant::now();
                        let boxes = Self::run_ocr(&ocr, &image_data, x, y, width, height);
                        let latency_ms = start.elapsed().as_millis() as u64;
                        println!(
                            "[PaddleOcrEngine] PaddleOCR inference completed in {}ms, produced {} detections.",
                            latency_ms,
                            boxes.len()
                        );
                        let _ = reply_to.send(OcrEngineOutput { boxes, latency_ms });
                    }
                    OcrRequest::UpdateConfig(new_config) => {
                        current_config = new_config;
                        println!(
                            "[PaddleOcrEngine] Configuration updated: model={}, lang={}, threads={}",
                            current_config.ocr_model,
                            current_config.language,
                            current_config.thread_count
                        );
                    }
                    OcrRequest::Shutdown => {
                        println!("[PaddleOcrEngine] Shutting down background worker.");
                        break;
                    }
                }
            }
        });

        Self { sender }
    }

    pub fn recognize(
        &self,
        image_data: Vec<u8>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Result<OcrEngineOutput, String> {
        let (reply_tx, reply_rx) = channel();
        self.sender
            .send(OcrRequest::ProcessImage {
                image_data,
                x,
                y,
                width,
                height,
                reply_to: reply_tx,
            })
            .map_err(|e| e.to_string())?;

        reply_rx.recv().map_err(|e| e.to_string())
    }

    fn run_ocr(
        ocr: &OAROCR,
        image_data: &[u8],
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Vec<OcrBoundingBox> {
        let width = width.max(1) as u32;
        let height = height.max(1) as u32;

        let rgba = match image::RgbaImage::from_raw(width, height, image_data.to_vec()) {
            Some(rgba) => rgba,
            None => {
                println!("[PaddleOcrEngine] Failed to create RGBA frame buffer for inference.");
                return Vec::new();
            }
        };
        let rgb: RgbImage = DynamicImage::ImageRgba8(rgba).into_rgb8();
        let images: Vec<RgbImage> = vec![rgb];

        let results = ocr.predict(images);
        let mut boxes = Vec::new();
        if let Ok(results) = results {
            for result in results {
                for region in result.recognized_text_regions() {
                    let text = region.text.as_deref().unwrap_or("").to_string();
                    let confidence = region.confidence.unwrap_or(0.0);
                    let bb: BoundingBox = region.bounding_box.clone();
                    let (x_min, y_min, x_max, y_max) = bb.aabb();
                    if x_max <= x_min || y_max <= y_min {
                        continue;
                    }
                    boxes.push(OcrBoundingBox {
                        x: (x_min + x as f32) as i32,
                        y: (y_min + y as f32) as i32,
                        width: (x_max - x_min) as i32,
                        height: (y_max - y_min) as i32,
                        text,
                        confidence,
                        // Normalized (0.0-1.0) frame-relative coordinates keep the
                        // overlay independent of absolute logical/physical resolutions.
                        norm_x: x_min as f32 / width as f32,
                        norm_y: y_min as f32 / height as f32,
                        norm_width: (x_max - x_min) as f32 / width as f32,
                        norm_height: (y_max - y_min) as f32 / height as f32,
                    });
                }
            }
        }

        boxes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ab_glyph::{FontRef, PxScale};
    use image::{Rgba, RgbaImage};
    use imageproc::drawing::{draw_hollow_rect_mut, draw_text_mut};
    use imageproc::rect::Rect;
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    /// Single embedded font for deterministic programmatic image generation.
    /// Ensure `tests/fixtures/DejaVuSans.ttf` exists in your project root.
    const TEST_FONT: &[u8] = include_bytes!("../tests/fixtures/DejaVuSans.ttf");

    struct DrawnText<'a> {
        text: &'a str,
        x: i32,
        y: i32,
        scale: f32,
        color: Rgba<u8>,
    }

    // -------------------------------------------------------------------------
    // Test Helpers
    // -------------------------------------------------------------------------

    fn dummy_config() -> AppConfig {
        AppConfig {
            ocr_model: "pp-ocrv6_small".to_string(),
            language: "en".to_string(),
            thread_count: 2,
            ..Default::default() // Remove if AppConfig does not derive Default
        }
    }

    fn render_synthetic_rgba(
        width: u32,
        height: u32,
        bg_color: Rgba<u8>,
        labels: &[DrawnText],
    ) -> Vec<u8> {
        let mut img = RgbaImage::from_pixel(width, height, bg_color);
        let font = FontRef::try_from_slice(TEST_FONT).expect("Invalid TTF test font");

        for label in labels {
            draw_text_mut(
                &mut img,
                label.color,
                label.x,
                label.y,
                PxScale::from(label.scale),
                &font,
                label.text,
            );
        }

        img.into_raw()
    }

    fn boxes_overlap(
        ax: i32,
        ay: i32,
        aw: i32,
        ah: i32,
        bx: i32,
        by: i32,
        bw: i32,
        bh: i32,
    ) -> bool {
        ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by
    }

    fn save_ocr_debug_image(
        filename: &str,
        rgba_data: &[u8],
        width: u32,
        height: u32,
        offset_x: i32,
        offset_y: i32,
        boxes: &[OcrBoundingBox],
    ) {
        let mut img = RgbaImage::from_raw(width, height, rgba_data.to_vec())
            .expect("Failed to reconstruct RgbaImage for debug visualization");

        let font = FontRef::try_from_slice(TEST_FONT).expect("Invalid TTF test font");
        let label_scale = PxScale::from(16.0);
        let box_color = Rgba([220, 38, 38, 255]); // Red box
        let text_color = Rgba([0, 128, 0, 255]); // Green label

        for b in boxes {
            let local_x = b.x - offset_x;
            let local_y = b.y - offset_y;

            if b.width > 0 && b.height > 0 {
                let outer = Rect::at(local_x, local_y).of_size(b.width as u32, b.height as u32);
                draw_hollow_rect_mut(&mut img, outer, box_color);

                if b.width > 2 && b.height > 2 {
                    let inner = Rect::at(local_x + 1, local_y + 1)
                        .of_size((b.width - 2) as u32, (b.height - 2) as u32);
                    draw_hollow_rect_mut(&mut img, inner, box_color);
                }
            }

            let caption = format!("{} ({:.0}%)", b.text, b.confidence * 100.0);
            draw_text_mut(
                &mut img,
                text_color,
                local_x.max(2),
                (local_y - 18).max(2),
                label_scale,
                &font,
                &caption,
            );
        }

        let out_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ocr_debug");
        fs::create_dir_all(&out_dir).expect("Failed to create target/ocr_debug directory");

        let out_path = out_dir.join(filename);
        img.save(&out_path)
            .unwrap_or_else(|e| panic!("Failed to save debug image {:?}: {}", out_path, e));

        println!("[OCR Debug] Saved visual result to: {}", out_path.display());
    }

    // -------------------------------------------------------------------------
    // Fast Unit Tests (`cargo test`)
    // -------------------------------------------------------------------------

    #[test]
    fn test_channel_returns_error_after_shutdown() {
        let engine = PaddleOcrEngine::new(dummy_config());
        thread::sleep(Duration::from_millis(100));

        engine
            .sender
            .send(OcrRequest::Shutdown)
            .expect("Failed to send Shutdown");
        thread::sleep(Duration::from_millis(100));

        let buf = vec![255u8; 10 * 10 * 4];
        assert!(
            engine.recognize(buf, 0, 0, 10, 10).is_err(),
            "Expected recognize() to fail after worker Shutdown"
        );
    }

    #[test]
    fn test_update_config_keeps_worker_alive() {
        let engine = PaddleOcrEngine::new(dummy_config());

        let mut updated = dummy_config();
        updated.language = "fr".to_string();
        updated.thread_count = 4;

        assert!(engine
            .sender
            .send(OcrRequest::UpdateConfig(updated))
            .is_ok());
        let _ = engine.sender.send(OcrRequest::Shutdown);
    }

    // -------------------------------------------------------------------------
    // Full Pipeline & Visual Tests (`cargo test -- --ignored --nocapture`)
    // -------------------------------------------------------------------------

    #[test]
    #[ignore = "Requires ONNX runtime and downloaded PP-OCRv6 model weights"]
    fn test_invalid_buffer_and_clamped_dimensions() {
        let ocr = create_ocr_engine().expect("Failed to initialize OAROCR");

        // Mismatched byte length (100 bytes instead of 10*10*4)
        let bad_buf = vec![255u8; 100];
        assert!(PaddleOcrEngine::run_ocr(&ocr, &bad_buf, 0, 0, 10, 10).is_empty());

        // Negative and zero dimensions clamp safely to 1x1
        let single_px = vec![255u8; 4];
        assert!(PaddleOcrEngine::run_ocr(&ocr, &single_px, 0, 0, -10, 0).is_empty());
    }

    #[test]
    #[ignore = "Requires ONNX runtime and downloaded PP-OCRv6 model weights"]
    fn test_blank_canvas_returns_zero_detections() {
        let engine = PaddleOcrEngine::new(dummy_config());
        let buf = render_synthetic_rgba(320, 120, Rgba([255, 255, 255, 255]), &[]);

        let out = engine
            .recognize(buf, 0, 0, 320, 120)
            .expect("recognize() failed");

        assert!(out.boxes.is_empty(), "Expected 0 boxes on blank image");
        let _ = engine.sender.send(OcrRequest::Shutdown);
    }

    #[test]
    #[ignore = "Requires ONNX runtime and downloaded PP-OCRv6 model weights"]
    fn test_text_detection_offset_and_visualization() {
        let engine = PaddleOcrEngine::new(dummy_config());

        let width = 520;
        let height = 240;
        let offset_x = 400;
        let offset_y = 300;

        let buf = render_synthetic_rgba(
            width,
            height,
            Rgba([255, 255, 255, 255]),
            &[
                DrawnText {
                    text: "INVOICE 2026",
                    x: 50,
                    y: 45,
                    scale: 34.0,
                    color: Rgba([0, 0, 0, 255]),
                },
                DrawnText {
                    text: "TOTAL: $149.99",
                    x: 50,
                    y: 135,
                    scale: 34.0,
                    color: Rgba([20, 20, 20, 255]),
                },
            ],
        );

        let out = engine
            .recognize(buf.clone(), offset_x, offset_y, width as i32, height as i32)
            .expect("recognize() failed");

        save_ocr_debug_image(
            "invoice_detection.png",
            &buf,
            width,
            height,
            offset_x,
            offset_y,
            &out.boxes,
        );

        let invoice_box = out
            .boxes
            .iter()
            .find(|b| b.text.to_uppercase().contains("INVOICE"))
            .unwrap_or_else(|| panic!("Missing 'INVOICE' in detections: {:?}", out.boxes));

        assert!(invoice_box.confidence > 0.7);
        assert!(
            boxes_overlap(
                invoice_box.x,
                invoice_box.y,
                invoice_box.width,
                invoice_box.height,
                offset_x + 40,
                offset_y + 35,
                260,
                60,
            ),
            "Detected box ({}, {}) did not overlap expected region",
            invoice_box.x,
            invoice_box.y
        );

        let _ = engine.sender.send(OcrRequest::Shutdown);
    }

    #[test]
    #[ignore = "Requires ONNX runtime and downloaded PP-OCRv6 model weights"]
    fn test_dark_mode_detection_and_visualization() {
        let engine = PaddleOcrEngine::new(dummy_config());

        let width = 480;
        let height = 200;

        let buf = render_synthetic_rgba(
            width,
            height,
            Rgba([30, 30, 30, 255]),
            &[DrawnText {
                text: "DARK MODE UI",
                x: 45,
                y: 75,
                scale: 34.0,
                color: Rgba([235, 235, 235, 255]),
            }],
        );

        let out = engine
            .recognize(buf.clone(), 0, 0, width as i32, height as i32)
            .expect("Dark mode recognize() failed");

        save_ocr_debug_image(
            "dark_mode_detection.png",
            &buf,
            width,
            height,
            0,
            0,
            &out.boxes,
        );

        let detected = out
            .boxes
            .iter()
            .any(|b| b.text.to_uppercase().contains("DARK"));
        assert!(detected, "Expected 'DARK' in results: {:?}", out.boxes);

        let _ = engine.sender.send(OcrRequest::Shutdown);
    }

    #[test]
    #[ignore = "Requires ONNX runtime and downloaded PP-OCRv6 model weights"]
    fn test_concurrent_workers_with_distinct_strings() {
        let engine = Arc::new(PaddleOcrEngine::new(dummy_config()));
        let words = ["ALPHA", "BRAVO", "CHARLIE", "DELTA"];
        let mut handles = Vec::new();

        for (idx, word) in words.iter().enumerate() {
            let eng = Arc::clone(&engine);
            let label = word.to_string();

            handles.push(thread::spawn(move || {
                let buf = render_synthetic_rgba(
                    300,
                    100,
                    Rgba([255, 255, 255, 255]),
                    &[DrawnText {
                        text: &label,
                        x: 30,
                        y: 30,
                        scale: 34.0,
                        color: Rgba([0, 0, 0, 255]),
                    }],
                );

                let res = eng
                    .recognize(buf, (idx as i32) * 100, 0, 300, 100)
                    .expect("Concurrent recognize failed");

                assert!(
                    res.boxes
                        .iter()
                        .any(|b| b.text.to_uppercase().contains(&label)),
                    "Thread {} expected '{}', got {:?}",
                    idx,
                    label,
                    res.boxes
                );
            }));
        }

        for h in handles {
            h.join().expect("Caller thread panicked");
        }

        let _ = engine.sender.send(OcrRequest::Shutdown);
    }
}
