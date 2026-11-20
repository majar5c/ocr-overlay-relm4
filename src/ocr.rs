use std::sync::mpsc::{Sender, Receiver, channel};
use std::thread;
use std::time::Instant;

use ocrs::{ImageSource, OcrEngine, OcrEngineParams, TextItem};
use rten::Model;
use crate::models::{OcrBoundingBox, OcrEngineOutput};
use crate::config::AppConfig;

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

const DETECTION_MODEL_URL: &str = "https://huggingface.co/robertknight/ocrs/resolve/main/text-detection-ssfbcj81.onnx";
const RECOGNITION_MODEL_URL: &str = "https://huggingface.co/robertknight/ocrs/resolve/main/text-rec-checkpoint-s52qdbqt.onnx";
const DETECTION_MODEL_FILENAME: &str = "text-detection-ssfbcj81.onnx";
const RECOGNITION_MODEL_FILENAME: &str = "text-rec-checkpoint-s52qdbqt.onnx";

fn ocr_model_dir() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    format!("{}/.local/share/ocr-overlay-relm4/models", home)
}

fn ensure_model(url: &str, filename: &str) -> Result<String, String> {
    let dir = ocr_model_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("failed to create OCR model dir {}: {}", dir, e))?;
    let path = format!("{}/{}", dir, filename);
    if !std::path::Path::new(&path).exists() {
        println!("[PaddleOcrEngine] Model not found at {}, downloading...", path);
        let resp = ureq::get(url)
            .call()
            .map_err(|e| format!("failed to download OCR model {}: {}", url, e))?;
        let body = resp.into_parts().1;
        let mut reader = body.into_reader();
        let mut bytes = Vec::new();
        use std::io::Read;
        reader
            .read_to_end(&mut bytes)
            .map_err(|e| format!("failed to read OCR model {}: {}", url, e))?;
        std::fs::write(&path, bytes).map_err(|e| format!("failed to write OCR model to {}: {}", path, e))?;
    }
    Ok(path)
}

fn create_engine(config: &AppConfig) -> Result<OcrEngine, String> {
    let _ = config; // engine params currently use defaults; model paths are resolved explicitly
    let detection_path = ensure_model(DETECTION_MODEL_URL, DETECTION_MODEL_FILENAME)?;
    let recognition_path = ensure_model(RECOGNITION_MODEL_URL, RECOGNITION_MODEL_FILENAME)?;
    println!(
        "[PaddleOcrEngine] Loading PaddleOCR models (detection: {}, recognition: {})",
        detection_path, recognition_path
    );
    let detection_model = Model::load_file(&detection_path).map_err(|e| e.to_string())?;
    let recognition_model = Model::load_file(&recognition_path).map_err(|e| e.to_string())?;
    let engine = OcrEngine::new(OcrEngineParams {
        detection_model: Some(detection_model),
        recognition_model: Some(recognition_model),
        ..Default::default()
    })
    .map_err(|e| e.to_string())?;
    Ok(engine)
}

impl PaddleOcrEngine {
    pub fn new(config: AppConfig) -> Self {
        let (sender, receiver): (Sender<OcrRequest>, Receiver<OcrRequest>) = channel();

        thread::spawn(move || {
            let engine = match create_engine(&config) {
                Ok(e) => e,
                Err(e) => {
                    println!("[PaddleOcrEngine] Failed to initialize OCR engine: {}", e);
                    return;
                }
            };

            let mut current_config = config;
            println!(
                "[PaddleOcrEngine] Background worker started with model: {}, threads: {}",
                current_config.ocr_model, current_config.thread_count
            );

            while let Ok(req) = receiver.recv() {
                match req {
                    OcrRequest::ProcessImage {
                        image_data,
                        x: _,
                        y: _,
                        width,
                        height,
                        reply_to,
                    } => {
                        let start = Instant::now();
                        let boxes = Self::run_ocr(&engine, &image_data, width, height);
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
                            current_config.ocr_model, current_config.language, current_config.thread_count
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

    pub fn recognize(&self, image_data: Vec<u8>, x: i32, y: i32, width: i32, height: i32) -> Result<OcrEngineOutput, String> {
        let (reply_tx, reply_rx) = channel();
        self.sender.send(OcrRequest::ProcessImage {
            image_data,
            x,
            y,
            width,
            height,
            reply_to: reply_tx,
        }).map_err(|e| e.to_string())?;

        reply_rx.recv().map_err(|e| e.to_string())
    }

    fn run_ocr(engine: &OcrEngine, image_data: &[u8], width: i32, height: i32) -> Vec<OcrBoundingBox> {
        let width = width.max(1) as u32;
        let height = height.max(1) as u32;

        let image_source = match ImageSource::from_bytes(image_data, (width, height)) {
            Ok(src) => src,
            Err(e) => {
                println!("[PaddleOcrEngine] Failed to create image source: {}", e);
                return Vec::new();
            }
        };

        let input = match engine.prepare_input(image_source) {
            Ok(input) => input,
            Err(e) => {
                println!("[PaddleOcrEngine] Failed to prepare OCR input: {}", e);
                return Vec::new();
            }
        };

        let words = engine.detect_words(&input);
        let lines = engine.find_text_lines(&input, &words.unwrap_or_default());
        let recognized = engine.recognize_text(&input, &lines);

        let mut boxes = Vec::new();
        if let Ok(recognized) = recognized {
            for line in recognized.into_iter().flatten() {
                for word in line.words() {
                    let text: String = word.chars().iter().map(|c| c.char).collect();
                    if text.trim().is_empty() {
                        continue;
                    }
                    let rect = TextItem::bounding_rect(&word);
                    let x = rect.left() as i32;
                    let y = rect.top() as i32;
                    let w = rect.width() as i32;
                    let h = rect.height() as i32;
                    boxes.push(OcrBoundingBox {
                        x,
                        y,
                        width: w,
                        height: h,
                        text,
                        confidence: 1.0,
                    });
                }
            }
        }

        boxes
    }
}
