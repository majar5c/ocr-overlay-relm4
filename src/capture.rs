pub struct ScreenCaptureBackend;

impl ScreenCaptureBackend {
    pub fn new() -> Self {
        Self
    }
    
    pub async fn capture_region(&self, x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
        println!("[ScreenCaptureBackend] Capturing region: x={}, y={}, w={}, h={}", x, y, w, h);
        vec![0u8; (w * h * 4) as usize]
    }

    pub async fn capture_fullscreen(&self) -> Vec<u8> {
        println!("[ScreenCaptureBackend] Capturing fullscreen");
        vec![0u8; (800 * 600 * 4) as usize]
    }
}
