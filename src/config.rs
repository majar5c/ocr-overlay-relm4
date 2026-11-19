#[derive(Debug, Clone)]
pub struct AppConfig {
    pub ocr_model: String,
    pub language: String,
    pub thread_count: usize,
    pub confidence_threshold: f32,
    pub translation_enabled: bool,
    pub tts_enabled: bool,
    pub clipboard_auto_copy: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ocr_model: "PaddleOCR (CPU)".to_string(),
            language: "en".to_string(),
            thread_count: 4,
            confidence_threshold: 0.7,
            translation_enabled: false,
            tts_enabled: false,
            clipboard_auto_copy: true,
        }
    }
}
