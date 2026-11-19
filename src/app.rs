
use relm4::gtk::prelude::*;
use relm4::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppState {
    Idle,
    RegionSelecting,
    OcrActive(OcrSubState),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrSubState {
    Standby,
    Displaying,
}

pub struct AppModel {
    pub state: AppState,
    pub last_latency: u64,
    pub current_model: String,
}

#[derive(Debug)]
pub enum AppMsg {
    StartRegionalCapture,
    StartFullscreenCapture,
    StopCapture,
    ToggleOcrCapture,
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
            set_default_size: (300, 250),

            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_spacing: 12,
                set_margin_all: 12,

                gtk::Label {
                    #[watch]
                    set_label: &format!("State: {:?}", model.state),
                },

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
            }
        }
    }

    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = AppModel {
            state: AppState::Idle,
            last_latency: 0,
            current_model: "PaddleOCR (CPU)".to_string(),
        };

        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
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
            _ => {}
        }
    }
}

impl Default for AppModel {
    fn default() -> Self {
        Self {
            state: AppState::Idle,
            last_latency: 0,
            current_model: "PaddleOCR (CPU)".to_string(),
        }
    }
}