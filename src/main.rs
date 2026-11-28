mod app;
mod capture;
mod config;
mod coords;
mod models;
mod ocr;
mod overlay;
mod pipeline;

use crate::app::AppModel;
use relm4::RelmApp;

fn main() {
    let app = RelmApp::new("org.majar5c.OcrOverlay");
    app.run::<AppModel>(());
}
