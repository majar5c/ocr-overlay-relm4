use crate::app::{AppState, OcrSubState};
use crate::models::OcrEngineOutput;
use gtk4::prelude::*;
use gtk4_layer_shell::LayerShell;
use relm4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub struct SharedState {
    pub state: AppState,
    pub drag_start: Option<(f64, f64)>,
    pub drag_current: Option<(f64, f64)>,
    pub ocr_output: Option<OcrEngineOutput>,
}

#[derive(Debug)]
pub enum OverlayMsg {
    UpdateOverlay(AppState),
    UpdateOcrResults(OcrEngineOutput),
    ClearOcrResults,
    DragBegin(f64, f64),
    DragUpdate(f64, f64),
    DragEnd(f64, f64),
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
        #[name = "window"]
        gtk::Window {
            set_title: Some("OCR Overlay"),
            set_default_size: (800, 600),
            set_decorated: false,

            #[name = "drawing_area"]
            gtk::DrawingArea {
            }
        }
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        root.init_layer_shell();
        root.set_layer(gtk4_layer_shell::Layer::Overlay);
        root.set_anchor(gtk4_layer_shell::Edge::Top, true);
        root.set_anchor(gtk4_layer_shell::Edge::Bottom, true);
        root.set_anchor(gtk4_layer_shell::Edge::Left, true);
        root.set_anchor(gtk4_layer_shell::Edge::Right, true);
        root.set_exclusive_zone(-1);
        root.set_namespace(Some("ocr-overlay"));

        // 1. Add a CSS class to your window in view! or init()
        root.add_css_class("transparent-window");

        // 2. Load a CssProvider with transparent background
        let provider = gtk::CssProvider::new();
        provider.load_from_data(
            "window.transparent-window { background-color: transparent; background-image: none; }",
        );

        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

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

        let shared_state = Rc::new(RefCell::new(SharedState {
            state: init,
            drag_start: None,
            drag_current: None,
            ocr_output: None,
        }));

        let widgets = view_output!();

        // Configure drawing area draw function
        let shared_for_draw = shared_state.clone();
        widgets
            .drawing_area
            .set_draw_func(move |_, cr, width, height| {
                let st = shared_for_draw.borrow();
                match st.state {
                    AppState::Idle => {
                        // Fully transparent
                    }
                    AppState::RegionSelecting => {
                        if let (Some((x1, y1)), Some((x2, y2))) = (st.drag_start, st.drag_current) {
                            let rx = x1.min(x2);
                            let ry = y1.min(y2);
                            let rw = (x2 - x1).abs();
                            let rh = (y2 - y1).abs();

                            if rw > 0.0 && rh > 0.0 {
                                // Border outline (blue accent #3399ff)
                                cr.set_source_rgba(0.2, 0.6, 1.0, 0.95);
                                cr.set_line_width(2.0);
                                cr.rectangle(rx, ry, rw, rh);
                                cr.stroke().unwrap();

                                let dim_text = format!("{} × {}", rw as i32, rh as i32);
                                cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
                                cr.select_font_face(
                                    "Sans",
                                    cairo::FontSlant::Normal,
                                    cairo::FontWeight::Bold,
                                );
                                cr.set_font_size(13.0);
                                let text_y = if ry > 24.0 { ry - 8.0 } else { ry + 20.0 };
                                cr.move_to(rx + 6.0, text_y);
                                let _ = cr.show_text(&dim_text);
                            }
                        } else {
                            // Fullscreen dark tint when not dragging yet
                            cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
                            cr.rectangle(0.0, 0.0, width as f64, height as f64);
                            cr.fill().unwrap();

                            // Instruction prompt at top center (white text)
                            let hint = "Click and drag to select region • Press Esc to cancel";
                            cr.set_source_rgba(1.0, 1.0, 1.0, 0.9);
                            cr.select_font_face(
                                "Sans",
                                cairo::FontSlant::Normal,
                                cairo::FontWeight::Normal,
                            );
                            cr.set_font_size(15.0);

                            let w_f = width as f64;
                            cr.move_to(w_f / 2.0 - 180.0, 40.0);
                            let _ = cr.show_text(hint);
                        }
                    }
                    AppState::OcrActive(OcrSubState::Standby) => {
                        // Transparent standby
                    }
                    AppState::OcrActive(OcrSubState::Displaying) => {
                        // Render OCR results bounding boxes and text
                        if let Some(ref output) = st.ocr_output {
                            for b in &output.boxes {
                                cr.set_source_rgba(0.08, 0.08, 0.08, 0.88);
                                cr.rectangle(
                                    b.x as f64,
                                    b.y as f64,
                                    b.width as f64,
                                    b.height as f64,
                                );
                                cr.fill().unwrap();

                                cr.set_source_rgba(0.2, 0.8, 0.4, 0.95);
                                cr.set_line_width(1.5);
                                cr.rectangle(
                                    b.x as f64,
                                    b.y as f64,
                                    b.width as f64,
                                    b.height as f64,
                                );
                                cr.stroke().unwrap();

                                cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
                                cr.select_font_face(
                                    "Sans",
                                    cairo::FontSlant::Normal,
                                    cairo::FontWeight::Bold,
                                );
                                cr.set_font_size(13.0);
                                cr.move_to((b.x + 8) as f64, (b.y + 22) as f64);
                                let _ = cr.show_text(&b.text);
                            }
                        } else {
                            // Fallback placeholder if no results yet
                            cr.set_source_rgba(0.08, 0.08, 0.08, 0.85);
                            cr.rectangle(60.0, 60.0, 320.0, 60.0);
                            cr.fill().unwrap();

                            cr.set_source_rgba(0.2, 0.8, 0.4, 1.0);
                            cr.set_line_width(2.0);
                            cr.rectangle(60.0, 60.0, 320.0, 60.0);
                            cr.stroke().unwrap();

                            cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
                            cr.select_font_face(
                                "Sans",
                                cairo::FontSlant::Normal,
                                cairo::FontWeight::Bold,
                            );
                            cr.set_font_size(14.0);
                            cr.move_to(80.0, 95.0);
                            let _ = cr.show_text("Trigger OCR to extract text");
                        }
                    }
                }
            });

        let drag = gtk::GestureDrag::new();

        let sender_b = sender.clone();
        drag.connect_drag_begin(move |_, x, y| {
            let _ = sender_b.input(OverlayMsg::DragBegin(x, y));
        });

        let sender_u = sender.clone();
        drag.connect_drag_update(move |_, x, y| {
            let _ = sender_u.input(OverlayMsg::DragUpdate(x, y));
        });

        let sender_e = sender.clone();
        drag.connect_drag_end(move |_, x, y| {
            let _ = sender_e.input(OverlayMsg::DragEnd(x, y));
        });

        widgets.drawing_area.add_controller(drag);

        let model = OverlayModel {
            state: init,
            window: root.clone(),
            drawing_area: widgets.drawing_area.clone(),
            drag_start: None,
            drag_current: None,
            shared_state,
        };

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
        match msg {
            OverlayMsg::UpdateOverlay(new_state) => {
                self.state = new_state;
                self.drag_start = None;
                self.drag_current = None;

                let mut st = self.shared_state.borrow_mut();
                st.state = self.state;
                st.drag_start = None;
                st.drag_current = None;
                if matches!(self.state, AppState::Idle) {
                    st.ocr_output = None;
                }
                drop(st);

                match self.state {
                    AppState::Idle => {
                        self.window.set_visible(false);
                        self.window
                            .set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
                    }
                    AppState::RegionSelecting => {
                        self.window.set_visible(true);
                        self.window
                            .set_keyboard_mode(gtk4_layer_shell::KeyboardMode::Exclusive);
                        if let Some(surface) = self.window.surface() {
                            surface.set_input_region(None);
                        }
                    }
                    AppState::OcrActive(_) => {
                        self.window.set_visible(true);
                        self.window
                            .set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
                        if let Some(surface) = self.window.surface() {
                            let empty = cairo::Region::create();
                            surface.set_input_region(Some(&empty));
                        }
                    }
                }
                self.drawing_area.queue_draw();
            }
            OverlayMsg::UpdateOcrResults(output) => {
                let mut st = self.shared_state.borrow_mut();
                st.ocr_output = Some(output);
                drop(st);
                self.drawing_area.queue_draw();
            }
            OverlayMsg::ClearOcrResults => {
                let mut st = self.shared_state.borrow_mut();
                st.ocr_output = None;
                drop(st);
                self.drawing_area.queue_draw();
            }
            OverlayMsg::DragBegin(x, y) => {
                if self.state == AppState::RegionSelecting {
                    self.drag_start = Some((x, y));
                    self.drag_current = Some((x, y));

                    let mut st = self.shared_state.borrow_mut();
                    st.drag_start = Some((x, y));
                    st.drag_current = Some((x, y));
                    drop(st);

                    self.drawing_area.queue_draw();
                }
            }
            OverlayMsg::DragUpdate(offset_x, offset_y) => {
                if self.state == AppState::RegionSelecting {
                    if let Some((start_x, start_y)) = self.drag_start {
                        let cur = (start_x + offset_x, start_y + offset_y);
                        self.drag_current = Some(cur);

                        let mut st = self.shared_state.borrow_mut();
                        st.drag_current = Some(cur);
                        drop(st);

                        self.drawing_area.queue_draw();
                    }
                }
            }
            OverlayMsg::DragEnd(offset_x, offset_y) => {
                if self.state == AppState::RegionSelecting {
                    if let Some((x1, y1)) = self.drag_start {
                        let x2 = x1 + offset_x;
                        let y2 = y1 + offset_y;

                        let rx = x1.min(x2);
                        let ry = y1.min(y2);
                        let rw = (x2 - x1).abs();
                        let rh = (y2 - y1).abs();

                        self.drag_start = None;
                        self.drag_current = None;

                        let mut st = self.shared_state.borrow_mut();
                        st.drag_start = None;
                        st.drag_current = None;
                        drop(st);

                        self.drawing_area.queue_draw();

                        if rw > 10.0 && rh > 10.0 {
                            let _ = _sender.output(OverlayOutput::RegionSelected(
                                rx as i32, ry as i32, rw as i32, rh as i32,
                            ));
                        } else {
                            let _ = _sender.output(OverlayOutput::CancelSelection);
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
    pub drawing_area: gtk::DrawingArea,
    pub drag_start: Option<(f64, f64)>,
    pub drag_current: Option<(f64, f64)>,
    pub shared_state: Rc<RefCell<SharedState>>,
}
