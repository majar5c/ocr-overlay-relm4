use crate::models::OcrEngineOutput;
use crate::config::AppConfig;

pub struct ProcessingPipeline {
    config: AppConfig,
}

impl ProcessingPipeline {
    pub fn new(config: AppConfig) -> Self {
        Self { config }
    }

    pub fn process(&self, mut output: OcrEngineOutput) -> OcrEngineOutput {
        // 1. Text Filtering / Confidence Cleanup
        output.boxes.retain(|b| b.confidence >= self.config.confidence_threshold);
        for b in &mut output.boxes {
            b.text = b.text.trim().to_string();
            b.text = b.text.split_whitespace().collect::<Vec<_>>().join(" ");
        }

        // 2. Translation stage (pluggable hook)
        if self.config.translation_enabled {
            for b in &mut output.boxes {
                b.text = format!("[TR] {}", b.text);
            }
        }

        // 3. TTS stage (pluggable hook)
        if self.config.tts_enabled && !output.boxes.is_empty() {
            let combined: String = output.boxes.iter().map(|b| b.text.clone()).collect::<Vec<_>>().join(" ");
            std::thread::spawn(move || {
                println!("[TTS Audio Output]: {}", combined);
            });
        }

        // 4. Clipboard auto-copy
        if self.config.clipboard_auto_copy && !output.boxes.is_empty() {
            let combined: String = output.boxes.iter().map(|b| b.text.clone()).collect::<Vec<_>>().join("\n");
            println!("[Clipboard Auto-Copy]:\n{}", combined);
        }

        output
    }
}
