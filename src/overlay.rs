use gtk4::prelude::*;
use relm4::prelude::*;
use gtk4_layer_shell::LayerShell;
use crate::app::{AppState, OcrSubState};

#[derive(Debug)]
pub enum OverlayMsg {
    UpdateOverlay(AppState),
}

#[derive(Debug)]
pub enum OverlayOutput {
    RegionSelected(i32, i32, i32, i32),
    CancelSelection,
}

#[relm4::component(pub)]
impl SimpleComponent for OverlayModel {
    type Init = AppState;
    type Input = OverlayMsg;
    type Output = OverlayOutput;

    view! {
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
        // Initialize layer shell using trait methods on root window
        root.init_layer_shell();
        root.set_layer(gtk4_layer_shell::Layer::Overlay);
        root.set_anchor(gtk4_layer_shell::Edge::Top, true);
        root.set_anchor(gtk4_layer_shell::Edge::Bottom, true);
        root.set_anchor(gtk4_layer_shell::Edge::Left, true);
        root.set_anchor(gtk4_layer_shell::Edge::Right, true);
        root.set_exclusive_zone(-1);
        root.set_namespace(Some("ocr-overlay"));

        root.connect_realize(move |w| {
            if let Some(surface) = w.surface() {
                let empty = cairo::Region::create();
                surface.set_input_region(Some(&empty));
            }
        });

        // Key controller for Esc
        let key_controller = gtk::EventControllerKey::new();
        let sender_clone = sender.clone();
        key_controller.connect_key_pressed(move |_, keyval, _, _| {
            if keyval == gtk4::gdk::Key::Escape {
                let _ = sender_clone.output(OverlayOutput::CancelSelection);
                true.into()
            } else {
                false.into()
            }
        });
        root.add_controller(key_controller);

        // Drag gesture for region selection
        let drag = gtk::GestureDrag::new();
        let start_x = std::rc::Rc::new(std::cell::Cell::new(0.0));
        let start_y = std::rc::Rc::new(std::cell::Cell::new(0.0));

        let sx = start_x.clone();
        let sy = start_y.clone();
        drag.connect_drag_begin(move |_, x, y| {
            sx.set(x);
            sy.set(y);
        });

        let sx2 = start_x.clone();
        let sy2 = start_y.clone();
        let sender_clone2 = sender.clone();
        drag.connect_drag_end(move |_, x, y| {
            let x1 = sx2.get();
            let y1 = sy2.get();
            let x2 = x1 + x;
            let y2 = y1 + y;

            let rx = x1.min(x2);
            let ry = y1.min(y2);
            let rw = (x2 - x1).abs();
            let rh = (y2 - y1).abs();

            if rw > 10.0 && rh > 10.0 {
                let _ = sender_clone2.output(OverlayOutput::RegionSelected(
                    rx as i32,
                    ry as i32,
                    rw as i32,
                    rh as i32,
                ));
            } else {
                let _ = sender_clone2.output(OverlayOutput::CancelSelection);
            }
        });
        root.add_controller(drag);

        let model = OverlayModel {
            state: init,
            window: root.clone(),
        };

        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
        match msg {
            OverlayMsg::UpdateOverlay(new_state) => {
                self.state = new_state;
                match self.state {
                    AppState::Idle => {
                        self.window.set_visible(false);
                        self.window.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
                    }
                    AppState::RegionSelecting => {
                        self.window.set_visible(true);
                        self.window.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::Exclusive);
                        if let Some(surface) = self.window.surface() {
                            surface.set_input_region(None);
                        }
                    }
                    AppState::OcrActive(_) => {
                        self.window.set_visible(true);
                        self.window.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
                        if let Some(surface) = self.window.surface() {
                            let empty = cairo::Region::create();
                            surface.set_input_region(Some(&empty));
                        }
                    }
                }
            }
        }
    }
}

pub struct OverlayModel {
    pub state: AppState,
    pub window: gtk::Window,
}
