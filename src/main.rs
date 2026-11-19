mod app;

use relm4::RelmApp;

use crate::app::AppModel;

fn main() {
    let app = RelmApp::new("org.example.ocr_overlay");
    app.run::<AppModel>(());
}
