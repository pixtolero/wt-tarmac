mod ui;

use adw::prelude::*;

fn main() {
    adw::init().expect("libadwaita could not be initialized");
    let application = adw::Application::builder()
        .application_id("io.github.pixtolero.wt_tarmac")
        .build();
    application.connect_startup(|application| ui::build_window(application));
    application.run();
}
