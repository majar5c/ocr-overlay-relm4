#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutConfig {
    pub start_regional_capture: String,
    pub start_fullscreen_capture: String,
    pub stop_capture: String,
    pub ocr_capture: String,
    pub ocr_capture_stop: String,
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        Self {
            start_regional_capture: "<Control><Shift>R".to_string(),
            start_fullscreen_capture: "<Control><Shift>F".to_string(),
            stop_capture: "<Control><Shift>X".to_string(),
            ocr_capture: "<Control><Shift>C".to_string(),
            ocr_capture_stop: "<Control><Shift>V".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub ocr_model: String,
    pub language: String,
    pub thread_count: usize,
    pub confidence_threshold: f32,
    pub translation_enabled: bool,
    pub tts_enabled: bool,
    pub clipboard_auto_copy: bool,
    pub shortcuts: ShortcutConfig,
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
            shortcuts: ShortcutConfig::default(),
        }
    }
}
