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
    let app = RelmApp::new("org.example.ocr_overlay");
    app.run::<AppModel>(());
}
