use gtk4::prelude::*;
use relm4::prelude::*;
use gtk4_layer_shell::LayerShell;
use crate::app::{AppState, OcrSubState};

#[derive(Debug)]
pub enum OverlayMsg {
    UpdateOverlay(AppState),
}

#[relm4::component(pub)]
impl SimpleComponent for OverlayModel {
    type Init = AppState;
    type Input = OverlayMsg;
    type Output = ();

    view! {
        #[name = "window"]
        gtk::Window {
            set_title: Some("OCR Overlay"),
            set_default_size: (800, 600),
            set_decorated: false,

            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_halign: gtk::Align::Fill,
                set_valign: gtk::Align::Fill,

                #[watch]
                set_opacity: if matches!(model.state, AppState::Idle) { 0.0 } else { 1.0 },

                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_halign: gtk::Align::Center,
                    set_valign: gtk::Align::Center,
                    
                    #[watch]
                    set_visible: matches!(model.state, AppState::OcrActive(OcrSubState::Displaying)),

                    gtk::Label {
                        set_label: "OCR Results will appear here",
                        add_css_class: "ocr-text-label",
                    }
                }
            }
        }
    }

    fn init(init: Self::Init, root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = OverlayModel {
            state: init,
        };

        let widgets = view_output!();

        // Initialize layer shell using trait methods
        widgets.window.init_layer_shell();
        widgets.window.set_layer(gtk4_layer_shell::Layer::Overlay);
        widgets.window.set_anchor(gtk4_layer_shell::Edge::Top, true);
        widgets.window.set_anchor(gtk4_layer_shell::Edge::Bottom, true);
        widgets.window.set_anchor(gtk4_layer_shell::Edge::Left, true);
        widgets.window.set_anchor(gtk4_layer_shell::Edge::Right, true);
        widgets.window.set_exclusive_zone(-1);
        widgets.window.set_namespace(Some("ocr-overlay"));

        widgets.window.connect_realize(move |w| {
            if let Some(surface) = w.surface() {
                let empty = cairo::Region::create();
                surface.set_input_region(Some(&empty));
            }
        });

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
        match msg {
            OverlayMsg::UpdateOverlay(new_state) => {
                self.state = new_state;
            }
        }
    }
}

pub struct OverlayModel {
    pub state: AppState,
}
