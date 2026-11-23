//! Logical <-> physical coordinate normalization for the OCR overlay pipeline.
//!
//! The Wayland layer-shell overlay surface (GTK drawing area) renders and
//! receives input in *logical* coordinates, while physical screen capture
//! backends (and the underlying PipeWire / screencast frame buffers) operate in
//! *physical* pixels. Displays using fractional scaling (e.g. 125% or 150%) make
//! the two spaces differ by the monitor scale factor.
//!
//! To avoid logical/physical resolution inconsistencies between the OCR frame
//! and the overlay surface, captured frames are normalized into logical overlay
//! space before inference / rendering, so bounding boxes stay aligned with the
//! source text.

/// Fallback scale factor used when no monitor scale can be resolved.
pub const FALLBACK_SCALE_FACTOR: f64 = 1.0;

use gtk4::gio::prelude::ListModelExtManual;
use gtk4::prelude::*;

/// Returns the current logical-to-physical scale factor of the display.
///
/// For fullscreen captures the frame spans all outputs, so the maximum scale
/// factor across all monitors is used.
pub fn display_scale_factor() -> f64 {
    let mut max_scale = FALLBACK_SCALE_FACTOR;
    if let Some(display) = gtk4::gdk::Display::default() {
        let monitors = display.monitors();
        let mut iter = monitors.iter::<gtk4::gdk::Monitor>();
        while let Some(Ok(m)) = iter.next() {
            let s = m.scale();
            if s > max_scale {
                max_scale = s;
            }
        }
    }
    max_scale
}

/// Converts a rectangle from logical (Wayland surface / overlay space)
/// coordinates into physical (frame buffer) pixels.
pub fn logical_to_physical(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scale: f64,
) -> (f64, f64, f64, f64) {
    (
        x * scale,
        y * scale,
        width * scale,
        height * scale,
    )
}

/// Converts a rectangle from physical (frame buffer) pixels into logical
/// (Wayland surface / overlay space) coordinates.
pub fn physical_to_logical(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scale: f64,
) -> (f64, f64, f64, f64) {
    (
        x / scale,
        y / scale,
        width / scale,
        height / scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_to_physical_scales_whole_rect() {
        let (x, y, w, h) = logical_to_physical(10.0, 20.0, 100.0, 50.0, 2.0);
        assert_eq!((x, y, w, h), (20.0, 40.0, 200.0, 100.0));
    }

    #[test]
    fn physical_to_logical_divides_whole_rect() {
        let (x, y, w, h) = physical_to_logical(20.0, 40.0, 200.0, 100.0, 2.0);
        assert_eq!((x, y, w, h), (10.0, 20.0, 100.0, 50.0));
    }

    #[test]
    fn conversions_round_trip_for_fractional_scaling() {
        let scale = 1.5;
        let logical = (7.0, 13.0, 320.0, 240.0);
        let physical = logical_to_physical(logical.0, logical.1, logical.2, logical.3, scale);
        let back = physical_to_logical(physical.0, physical.1, physical.2, physical.3, scale);
        assert!((back.0 - logical.0).abs() < 1e-3);
        assert!((back.1 - logical.1).abs() < 1e-3);
        assert!((back.2 - logical.2).abs() < 1e-3);
        assert!((back.3 - logical.3).abs() < 1e-3);
    }

    #[test]
    fn conversions_round_trip_for_integer_scaling() {
        let logical = (0.0, 0.0, 1920.0, 1080.0);
        let physical = logical_to_physical(logical.0, logical.1, logical.2, logical.3, 1.0);
        let back = physical_to_logical(physical.0, physical.1, physical.2, physical.3, 1.0);
        assert_eq!(back, logical);
    }
}
