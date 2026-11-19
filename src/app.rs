use relm4::gtk::prelude::*;
use relm4::prelude::*;
use crate::overlay::{OverlayModel, OverlayMsg};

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
    pub is_capturing: bool,
    pub overlay: Controller<OverlayModel>,
}

#[derive(Debug)]
pub enum AppMsg {
    StartRegionalCapture,
    StartFullscreenCapture,
    StopCapture,
    OcrCapture,
    OcrCaptureStop,
    CancelSelection,
}

#[relm4::component(pub)]
impl SimpleComponent for AppModel {
    type Init = ();
    type Input = AppMsg;
    type Output = ();

    view! {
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
            .detach();

        let model = AppModel {
            state: AppState::Idle,
            last_latency_ms: 0,
            current_model: "PaddleOCR (CPU)".to_string(),
            is_capturing: false,
            overlay,
        };

        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
        let old_state = self.state;
        match msg {
            AppMsg::StartRegionalCapture => {
                println!("Starting Regional Capture");
                self.state = AppState::RegionSelecting;
            }
            AppMsg::StartFullscreenCapture => {
                println!("Starting Full-Screen Capture");
                self.state = AppState::OcrActive(OcrSubState::Standby);
            }
            AppMsg::StopCapture => {
                println!("Stopping Capture");
                self.state = AppState::Idle;
            }
            AppMsg::OcrCapture => {
                if let AppState::OcrActive(OcrSubState::Standby) = self.state {
                    println!("Triggering OCR...");
                    self.state = AppState::OcrActive(OcrSubState::Displaying);
                    self.last_latency_ms = 450;
                } else if let AppState::OcrActive(OcrSubState::Displaying) = self.state {
                     println!("Refreshing OCR...");
                     self.last_latency_ms = 380;
                }
            }
            AppMsg::OcrCaptureStop => {
                if let AppState::OcrActive(OcrSubState::Displaying) = self.state {
                    println!("Clearing OCR Overlay");
                    self.state = AppState::OcrActive(OcrSubState::Standby);
                }
            }
            AppMsg::CancelSelection => {
                println!("Cancelling Selection");
                self.state = AppState::Idle;
            }
        }

        if old_state != self.state {
            let _ = self.overlay.emit(OverlayMsg::UpdateOverlay(self.state));
        }
    }
}
