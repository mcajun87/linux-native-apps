mod api; mod app; mod icons; mod model; mod upload;

use gtk::prelude::*;

fn main() {
    let app = gtk::Application::builder().application_id("org.aivideoforge.Native").build();
    app.connect_activate(|gtk_app| {
        app::run(gtk_app);
    });
    app.run();
}
