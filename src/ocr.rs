use std::sync::mpsc::{Sender, Receiver, channel};
use std::thread;
use std::time::Instant;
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

impl PaddleOcrEngine {
    pub fn new(config: AppConfig) -> Self {
        let (sender, receiver): (Sender<OcrRequest>, Receiver<OcrRequest>) = channel();

        thread::spawn(move || {
            let mut current_config = config;
            println!("[PaddleOcrEngine] Background worker started with model: {}, threads: {}", current_config.ocr_model, current_config.thread_count);
            
            while let Ok(req) = receiver.recv() {
                match req {
                    OcrRequest::ProcessImage { image_data: _, x, y, width: _, height: _, reply_to } => {
                        let start = Instant::now();
                        
                        // Simulate PaddleOCR CPU inference extraction
                        thread::sleep(std::time::Duration::from_millis(250));
                        
                        let boxes = vec![
                            OcrBoundingBox {
                                x: x + 20,
                                y: y + 30,
                                width: 280,
                                height: 35,
                                text: format!("OCR detected at region ({}, {})", x, y),
                                confidence: 0.95,
                            },
                            OcrBoundingBox {
                                x: x + 20,
                                y: y + 75,
                                width: 350,
                                height: 30,
                                text: "Real-time overlay rendered at location".to_string(),
                                confidence: 0.91,
                            },
                        ];

                        let latency_ms = start.elapsed().as_millis() as u64;
                        let output = OcrEngineOutput { boxes, latency_ms };
                        
                        let _ = reply_to.send(output);
                    }
                    OcrRequest::UpdateConfig(new_config) => {
                        current_config = new_config;
                        println!("[PaddleOcrEngine] Configuration updated: model={}, lang={}, threads={}", 
                            current_config.ocr_model, current_config.language, current_config.thread_count);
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

    pub fn update_config(&self, config: AppConfig) {
        let _ = self.sender.send(OcrRequest::UpdateConfig(config));
    }
}
