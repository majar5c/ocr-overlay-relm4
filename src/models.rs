#[derive(Debug, Clone)]
pub struct OcrBoundingBox {
    /// Absolute logical coordinates (overlay space) of the box.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub text: String,
    pub confidence: f32,
    /// Normalized position (0.0–1.0) relative to the captured frame, used to
    /// keep overlay rendering independent of absolute pixel resolutions.
    pub norm_x: f32,
    pub norm_y: f32,
    pub norm_width: f32,
    pub norm_height: f32,
}

#[derive(Debug, Clone)]
pub struct OcrEngineOutput {
    pub boxes: Vec<OcrBoundingBox>,
    pub latency_ms: u64,
}
