#[derive(Debug, Clone)]
pub struct OcrBoundingBox {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub text: String,
    pub confidence: f32,
}

#[derive(Debug, Clone)]
pub struct OcrEngineOutput {
    pub boxes: Vec<OcrBoundingBox>,
    pub latency_ms: u64,
}
