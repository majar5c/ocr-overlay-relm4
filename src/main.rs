mod actions;
mod app;
mod capture;
mod config;
mod coords;
mod models;
mod ocr;
mod overlay;
mod pipeline;

use crate::actions::APP_ID;
use crate::app::AppModel;
use relm4::RelmApp;

fn main() {
    let app = RelmApp::new(APP_ID);
    app.run::<AppModel>(());
}
