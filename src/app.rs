use relm4::gtk::prelude::*;
use relm4::prelude::*;
use crate::overlay::{OverlayModel, OverlayMsg, OverlayOutput};
use crate::ocr::PaddleOcrEngine;
use crate::capture::ScreenCaptureBackend;
use crate::pipeline::ProcessingPipeline;
use crate::config::AppConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    Idle,
    RegionSelecting,
    OcrActive(OcrSubState),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrSubState {
    Standby,
    Displaying,
}

impl std::fmt::Display for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppState::Idle => write!(f, "IDLE"),
            AppState::RegionSelecting => write!(f, "REGION_SELECTING"),
            AppState::OcrActive(sub) => match sub {
                OcrSubState::Standby => write!(f, "OCR_STANDBY"),
                OcrSubState::Displaying => write!(f, "OCR_DISPLAYING"),
            },
        }
    }
}

pub struct AppModel {
    pub state: AppState,
    pub last_latency_ms: u64,
    pub current_model: String,
    pub overlay: Controller<OverlayModel>,
    pub main_window: gtk::Window,
    pub selected_region: Option<(i32, i32, i32, i32)>,
    pub ocr_engine: PaddleOcrEngine,
    pub capture_backend: ScreenCaptureBackend,
    pub pipeline: ProcessingPipeline,
}

#[derive(Debug)]
pub enum AppMsg {
    StartRegionalCapture,
    StartFullscreenCapture,
    StopCapture,
    OcrCapture,
    OcrCaptureStop,
    CancelSelection,
    RegionSelected(i32, i32, i32, i32),
}

#[relm4::component(pub)]
impl SimpleComponent for AppModel {
    type Init = ();
    type Input = AppMsg;
    type Output = ();

    view! {
        #[name = "main_window"]
        gtk::Window {
            set_title: Some("OCR Overlay Control"),
            set_default_size: (300, 350),

            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_spacing: 12,
                set_margin_all: 12,

                // Status Indicator Section
                gtk::Frame {
                    set_label: Some("Status"),
                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_spacing: 4,
                        set_margin_all: 8,

                        gtk::Label {
                            #[watch]
                            set_label: &format!("State: {}", model.state),
                            set_halign: gtk::Align::Start,
                        },
                        gtk::Label {
                            #[watch]
                            set_label: &model.current_model,
                            set_halign: gtk::Align::Start,
                        },
                        gtk::Label {
                            #[watch]
                            set_label: &format!("Latency: {}ms", model.last_latency_ms),
                            set_halign: gtk::Align::Start,
                        },
                        gtk::Label {
                            #[watch]
                            set_label: &match model.selected_region {
                                Some((x, y, w, h)) => format!("Region: [{}, {}, {}, {}]", x, y, w, h),
                                None => "Region: None (Full Screen)".to_string(),
                            },
                            set_halign: gtk::Align::Start,
                        },
                    }
                },

                // Capture Controls Section
                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 8,

                    gtk::Button {
                        set_label: "Regional Capture",
                        #[watch]
                        set_sensitive: model.state == AppState::Idle,
                        connect_clicked => AppMsg::StartRegionalCapture,
                    },

                    gtk::Button {
                        set_label: "Full-Screen Capture",
                        #[watch]
                        set_sensitive: model.state == AppState::Idle,
                        connect_clicked => AppMsg::StartFullscreenCapture,
                    },

                    gtk::Button {
                        set_label: "Stop Capture",
                        #[watch]
                        set_sensitive: matches!(model.state, AppState::OcrActive(_)),
                        connect_clicked => AppMsg::StopCapture,
                    },
                },

                // Quick Action Section
                gtk::Box {
                    set_orientation: gtk::Orientation::Horizontal,
                    set_spacing: 6,
                    set_halign: gtk::Align::Center,

                    gtk::Button {
                        set_label: "Trigger OCR",
                        #[watch]
                        set_sensitive: matches!(model.state, AppState::OcrActive(OcrSubState::Standby)),
                        connect_clicked => AppMsg::OcrCapture,
                    },
                    gtk::Button {
                        set_label: "Clear Overlay",
                        #[watch]
                        set_sensitive: matches!(model.state, AppState::OcrActive(OcrSubState::Displaying)),
                        connect_clicked => AppMsg::OcrCaptureStop,
                    },
                }
            }
        }
    }

    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let overlay = OverlayModel::builder()
            .launch(AppState::Idle)
            .forward(sender.input_sender(), |output| match output {
                OverlayOutput::RegionSelected(x, y, w, h) => AppMsg::RegionSelected(x, y, w, h),
                OverlayOutput::CancelSelection => AppMsg::CancelSelection,
            });

        let capture_backend = ScreenCaptureBackend::new();
        let config = AppConfig::default();
        let ocr_engine = PaddleOcrEngine::new(config.clone());
        let pipeline = ProcessingPipeline::new(config);

        let model = AppModel {
            state: AppState::Idle,
            last_latency_ms: 0,
            current_model: "PaddleOCR (CPU)".to_string(),
            overlay,
            main_window: root.clone(),
            selected_region: None,
            ocr_engine,
            capture_backend,
            pipeline,
        };

        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
        let old_state = self.state;
        match msg {
            AppMsg::StartRegionalCapture => {
                println!("Starting Regional Capture");
                self.main_window.set_visible(false);
                self.state = AppState::RegionSelecting;
            }
            AppMsg::StartFullscreenCapture => {
                println!("Starting Full-Screen Capture");
                self.selected_region = None;
                self.state = AppState::OcrActive(OcrSubState::Standby);
            }
            AppMsg::StopCapture => {
                println!("Stopping Capture");
                self.main_window.set_visible(true);
                self.state = AppState::Idle;
                let _ = self.overlay.emit(OverlayMsg::ClearOcrResults);
            }
            AppMsg::OcrCapture => {
                if matches!(self.state, AppState::OcrActive(OcrSubState::Standby) | AppState::OcrActive(OcrSubState::Displaying)) {
                    println!("Triggering OCR extraction & pipeline execution...");
                    let capture_result = match self.selected_region {
                        Some((x, y, w, h)) => self.capture_backend.capture_region(x, y, w, h),
                        None => self.capture_backend.capture_fullscreen(),
                    };
                    let (image_data, width, height) = match capture_result {
                        Ok(frame) => frame,
                        Err(e) => {
                            println!("Screen capture failed: {}", e);
                            return;
                        }
                    };
                    let (x, y, _, _) = self.selected_region.unwrap_or((0, 0, 0, 0));
                    match self.ocr_engine.recognize(image_data, x, y, width, height) {
                        Ok(raw_output) => {
                            let mut processed = self.pipeline.process(raw_output);
                            self.last_latency_ms = processed.latency_ms;
                            println!("OCR completed in {}ms, detected {} text blocks.", processed.latency_ms, processed.boxes.len());

                            // Convert normalized (0.0-1.0 frame-relative) boxes into
                            // absolute logical overlay coordinates before rendering.
                            for b in &mut processed.boxes {
                                b.x = (b.norm_x * width as f32 + x as f32) as i32;
                                b.y = (b.norm_y * height as f32 + y as f32) as i32;
                                b.width = (b.norm_width * width as f32) as i32;
                                b.height = (b.norm_height * height as f32) as i32;
                            }

                            let _ = self.overlay.emit(OverlayMsg::UpdateOcrResults(processed));
                        }
                        Err(e) => {
                            println!("OCR recognition failed: {}", e);
                        }
                    }
                    self.state = AppState::OcrActive(OcrSubState::Displaying);
                }
            }
            AppMsg::OcrCaptureStop => {
                if let AppState::OcrActive(OcrSubState::Displaying) = self.state {
                    println!("Clearing OCR Overlay");
                    let _ = self.overlay.emit(OverlayMsg::ClearOcrResults);
                    self.state = AppState::OcrActive(OcrSubState::Standby);
                }
            }
            AppMsg::CancelSelection => {
                println!("Cancelling Selection");
                self.main_window.set_visible(true);
                self.state = AppState::Idle;
            }
            AppMsg::RegionSelected(x, y, w, h) => {
                println!("Region Selected: x={}, y={}, w={}, h={}", x, y, w, h);
                self.selected_region = Some((x, y, w, h));
                self.main_window.set_visible(true);
                self.state = AppState::OcrActive(OcrSubState::Standby);
            }
        }

        if old_state != self.state {
            let _ = self.overlay.emit(OverlayMsg::UpdateOverlay(self.state));
        }
    }
}
