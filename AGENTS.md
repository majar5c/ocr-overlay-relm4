# AGENTS.md — Wayland Real-Time OCR Overlay Application

## 1. Project Overview
This project is a Linux Wayland desktop overlay application that performs on-demand or real-time OCR extraction (defaulting to `PaddleOCR` on CPU) and renders semi-transparent text labels directly over detected screen regions, with pluggable post-processing pipelines (translation, TTS, clipboard).

### Target Environment
- **OS / Display Server:** Linux on Wayland (primary support: wlroots-based compositors like Sway/Hyprland and KDE Plasma 6; graceful fallback for GNOME).
- **Default Inference Engine:** `PaddleOCR` (CPU-optimized via ONNX Runtime or Paddle Inference).
- **Architecture:** Modular separation between UI/Control Window, Wayland Overlay Surface, Screen Capture Backend, and OCR/Processing Pipeline.

---

## 2. Application State Machine (Strict Enforcement)

Agents implementing UI or state logic MUST strictly adhere to these states and transitions:

1. **`IDLE` (Default)**
   - **UI:** `"Regional Capture"` = Enabled | `"Full-Screen Capture"` = Enabled | `"Stop Capture"` = Disabled (grayed out).
   - **Overlay:** Destroyed or completely unmapped.
2. **`REGION_SELECTING`**
   - **Trigger:** User clicks `"Regional Capture"` (or triggers its shortcut) from `IDLE`.
   - **Behavior:**
     - Main GUI window is hidden/minimized (do NOT attempt X11-style Z-order manipulation).
     - Full-screen transparent Wayland layer-shell overlay maps with **exclusive keyboard focus** (`zwlr_layer_surface_v1::keyboard_interactivity = exclusive`) to intercept all key events and prevent accidental input to underlying apps.
     - User clicks two points (or clicks-and-drags) to define a bounding box `(x, y, width, height)`.
   - **Transitions:**
     - `Esc` pressed -> Cancel selection, destroy overlay, restore main GUI -> **`IDLE`**.
     - Valid region confirmed -> Store region coordinates, release exclusive keyboard grab -> **`OCR_ACTIVE`**.
3. **`OCR_ACTIVE`**
   - **Trigger:** User clicks `"Full-Screen Capture"` from `IDLE` (sets target region to full screen) OR finishes defining a region in `REGION_SELECTING`.
   - **UI:** `"Regional Capture"` = Disabled | `"Full-Screen Capture"` = Disabled | `"Stop Capture"` = Enabled.
   - **Sub-states:**
     - **`OCR_STANDBY`:** Overlay is hidden/fully transparent and **click-through** (empty input region). Waiting for trigger.
     - **`OCR_DISPLAYING`:** Triggered by `ocr_capture` shortcut. Captures target region -> runs OCR & processing pipeline -> renders low-transparency background boxes with detected/processed text at exact bounding-box coordinates. Overlay remains **click-through** (unless user explicitly toggles text-selection mode).
   - **Transitions:**
     - `ocr_capture` shortcut pressed -> Re-run capture + OCR + pipeline, refresh overlay labels in-place -> **`OCR_DISPLAYING`**.
     - `ocr_capture_stop` shortcut pressed -> Clear rendered labels and hide/make overlay fully transparent -> **`OCR_STANDBY`**.
     - `"Stop Capture"` button clicked (or global stop shortcut) -> Destroy overlay, clear cached frames, reset UI buttons -> **`IDLE`**.

---

## 3. UI & Functional Specifications

### Page 1: Capture Control
- **Controls:**
  - `"Regional Capture"` button
  - `"Full-Screen Capture"` button
  - `"Stop Capture"` button (disabled in `IDLE`)
- **Tooltips:** Every action button MUST display a dynamic hover tooltip showing its currently bound shortcut (e.g., `"Regional Capture (Ctrl+Shift+R)"`).
- **Status Indicator:** Display current state (`IDLE`, `STANDBY`, `ACTIVE`), active OCR model, and last inference latency (ms).

### Page 2: Shortcut Keybindings
- Configurable bindings for:
  1. `start_regional_capture`
  2. `start_fullscreen_capture`
  3. `stop_capture`
  4. `ocr_capture` (trigger/refresh OCR detection & overlay) (default global keybind: 'Ctrl+[')
  5. `ocr_capture_stop` (clear/hide active OCR overlay labels) (default global keybind: 'Ctrl+]')
- **Wayland Implementation Rule:** Do NOT use X11 global key-grabbing libraries (e.g., `pynput`, `XGrabKey`). Implement global shortcuts via **`org.freedesktop.portal.GlobalShortcuts`** (XDG Desktop Portal) AND expose CLI flags / D-Bus methods (e.g., `app --trigger ocr_capture`) so users on compositors without portal support can bind keys directly in their compositor config (Hyprland, Sway, etc.).

### Page 3: Settings & Processing Pipeline
- **OCR Engine Config:**
  - Model selector (Default: `PaddleOCR` CPU; allow switching language packs e.g., `en`, `ch`, `japan`, `korean`, model precision/version, and custom model directory paths).
  - Thread count / CPU execution provider settings.
- **Processing Pipeline (Pluggable Hooks):**
  - Chainable post-OCR stages executed asynchronously before/during overlay render:
    1. **Text Filtering / Cleanup** (confidence threshold slider, regex/whitespace normalization).
    2. **Translation** (optional stage: replaces or appends translated text onto the overlay bounding boxes).
    3. **TTS (Text-to-Speech)** (optional stage: speaks detected/translated text via local/system TTS engine).
    4. **Clipboard Auto-Copy** (optional toggle).
- **Overlay Appearance:** Font family, font size scaling, label background opacity (low-transparency), text color, and bounding box padding.

---

## 4. Wayland Technical Constraints & Architecture Rules

1. **Overlay Windowing (`wlr-layer-shell`):**
   - Use `gtk4-layer-shell` or `layer-shell-qt` (depending on toolkit choice) targeting the `OVERLAY` layer.
   - Set anchor to all 4 edges (`TOP | BOTTOM | LEFT | RIGHT`) and `exclusive_zone = -1` so panels/bars do not shift the overlay coordinate space.
   - **Click-Through:** In `OCR_ACTIVE`, set the Wayland surface `wl_region` input mask to an empty rectangle so mouse clicks pass cleanly to underlying applications.
2. **Screen Capture:**
   - Primary: `org.freedesktop.portal.ScreenCast` (PipeWire stream) for persistent, prompt-free frame grabs during `OCR_ACTIVE` refreshes.
   - Fallback: `zwlr_screencopy_manager_v1` for wlroots compositors when single-frame grabs are preferred.
   - **Never** invoke interactive screenshot portals that flash the screen or play shutter sounds on every `ocr_capture` trigger.
3. **HiDPI / Fractional Scaling:**
   - Always normalize coordinates between logical Wayland surface space (where the overlay lies) and physical PipeWire/screencopy pixel buffers.
4. **Concurrency & Performance:**
   - Keep `PaddleOCR` loaded in a persistent background worker thread/process—never re-initialize the model per capture.
   - Overlay rendering must never block the UI thread; drop stale frames if `ocr_capture` is spammed faster than CPU inference completes.

---

## 5. Critical Test Cases (Definition of Done)

Before marking any milestone complete, verify all critical test cases pass:

- [ ] **TC-01 (State & Button Sync):** Verify `"Stop Capture"` is disabled on launch; clicking `"Regional Capture"` or `"Full-Screen Capture"` disables both start buttons and enables `"Stop Capture"`; clicking `"Stop Capture"` restores initial states.
- [ ] **TC-02 (Input Isolation in Selection):** In `REGION_SELECTING`, pressing arbitrary keys (e.g., `Space`, `Enter`, `a-z`) does NOT type into or trigger shortcuts in background windows. Pressing `Esc` cleanly aborts to `IDLE`.
- [ ] **TC-03 (Overlay Alignment & Scaling):** On a display with fractional scaling (e.g., `125%` or `150%`) and multi-monitor setups, painted OCR text labels align within `±2px` of the underlying source text.
- [ ] **TC-04 (Click-Through Behavior):** While OCR labels are visible (`OCR_DISPLAYING`), clicking on a label passes the mouse click through to the underlying window without focusing or disrupting the overlay.
- [ ] **TC-05 (Refresh & Clear Cycle):** Pressing `ocr_capture` renders labels; pressing `ocr_capture_stop` hides them immediately; pressing `ocr_capture` again updates labels with new screen content without memory leaks or stale bounding boxes.
- [ ] **TC-06 (CPU Inference Latency):** Full pipeline execution (frame grab + PaddleOCR CPU inference + overlay paint) completes within `< 800ms` for a standard 1080p region on a mid-range x86_64 CPU.
- [ ] **TC-07 (Pipeline Modularity):** Enabling Translation updates the overlay labels with translated text; enabling TTS speaks the text asynchronously without freezing overlay rendering.

---

## 6. Coding & Repository Conventions
- **Separation of Concerns:** Keep Wayland protocol bindings strictly isolated from OCR inference and UI views so backends can be mocked in headless CI tests.
- **Configuration Persistence:** Store keybindings, model paths, and pipeline settings in `~/.config/<app-name>/config.toml` (or `.json`) using XDG Base Directory standards.
- **Error Handling:** Surface missing Wayland protocols (e.g., running under GNOME without layer-shell) or missing PaddleOCR model weights via non-blocking UI notifications rather than silent crashes.

---
## 7. Additional instructions
- Avoid directly editting `Cargo.toml`. Instead use `cargo add` to let cargo resolve dependencies for you.
- Use cargo check after every refactoring before moving on. Ensure no unexpected errors are in the way.
- Whenever a new feature compiles, wait for user response before preceeding.