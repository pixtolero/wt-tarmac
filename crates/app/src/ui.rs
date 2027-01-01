use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use adw::prelude::*;
use wt_tarmac_core::{
    game::{detect_game, validate_game_root},
    skins::{ensure_skins_root, installed_skins, InstalledSkin},
};

#[derive(Default)]
struct State {
    game_root: Option<PathBuf>,
    skins: Vec<InstalledSkin>,
    query: String,
}

struct Ui {
    application: adw::Application,
    window: adw::ApplicationWindow,
    game_label: gtk::Label,
    status_label: gtk::Label,
    search_entry: gtk::SearchEntry,
    skin_list: gtk::ListBox,
    choose_button: gtk::Button,
    refresh_button: gtk::Button,
    open_button: gtk::Button,
    live_button: gtk::Button,
    state: RefCell<State>,
}

pub fn build_window(application: &adw::Application) {
    let ui = Rc::new(Ui::new(application));
    ui.connect_actions();
    ui.initialize();
    ui.window.present();
}

impl Ui {
    fn new(application: &adw::Application) -> Self {
        let window = adw::ApplicationWindow::builder()
            .application(application)
            .title("WT Tarmac")
            .default_width(1000)
            .default_height(700)
            .build();

        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new(
            "WT Tarmac",
            "War Thunder skin manager",
        )));

        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(18)
            .margin_top(24)
            .margin_bottom(24)
            .margin_start(24)
            .margin_end(24)
            .build();

        let heading = gtk::Label::builder()
            .label("War Thunder Skin Manager for Linux")
            .xalign(0.0)
            .wrap(true)
            .build();
        heading.add_css_class("title-2");
        content.append(&heading);

        let game_row = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(12)
            .build();
        let game_label = gtk::Label::builder()
            .label("No installation detected")
            .xalign(0.0)
            .wrap(true)
            .hexpand(true)
            .build();
        let choose_button = gtk::Button::with_label("Choose game folder");
        choose_button.set_valign(gtk::Align::Center);
        game_row.append(&game_label);
        game_row.append(&choose_button);
        content.append(&game_row);
        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

        let skins_heading = gtk::Label::builder()
            .label("Installed skins")
            .xalign(0.0)
            .build();
        skins_heading.add_css_class("title-3");
        content.append(&skins_heading);

        let search_entry = gtk::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Search for a skin"));
        content.append(&search_entry);

        let skin_list = gtk::ListBox::new();
        skin_list.set_selection_mode(gtk::SelectionMode::Single);
        skin_list.add_css_class("boxed-list");
        let scrolled_list = gtk::ScrolledWindow::builder()
            .child(&skin_list)
            .vexpand(true)
            .build();
        content.append(&scrolled_list);

        let actions = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(12)
            .build();
        let refresh_button = gtk::Button::with_label("Refresh");
        let open_button = gtk::Button::with_label("Open UserSkins");
        open_button.set_sensitive(false);
        let live_button = gtk::Button::with_label("Browse WT Live");
        actions.append(&refresh_button);
        actions.append(&open_button);
        actions.append(&live_button);
        content.append(&actions);

        let status_label = gtk::Label::builder()
            .label("Select your War Thunder installation.")
            .xalign(0.0)
            .wrap(true)
            .build();
        status_label.add_css_class("dim-label");
        content.append(&status_label);

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&content));
        window.set_content(Some(&toolbar));

        Self {
            application: application.clone(),
            window,
            game_label,
            status_label,
            search_entry,
            skin_list,
            choose_button,
            refresh_button,
            open_button,
            live_button,
            state: RefCell::new(State::default()),
        }
    }

    fn connect_actions(self: &Rc<Self>) {
        let ui = Rc::clone(self);
        self.choose_button
            .connect_clicked(move |_| ui.choose_game_folder());

        let ui = Rc::clone(self);
        self.refresh_button
            .connect_clicked(move |_| ui.refresh_skins());

        let ui = Rc::clone(self);
        self.open_button
            .connect_clicked(move |_| ui.open_user_skins());

        let ui = Rc::clone(self);
        self.live_button.connect_clicked(move |_| {
            let game_root = ui.state.borrow().game_root.clone();
            let application = ui.application.clone();
            let refresh_ui = Rc::clone(&ui);
            crate::live_ui::build_window(
                &application,
                game_root,
                Rc::new(move || refresh_ui.refresh_skins()),
            );
        });

        let ui = Rc::clone(self);
        self.search_entry.connect_search_changed(move |entry| {
            ui.state.borrow_mut().query = entry.text().to_string();
            ui.render_skins();
        });
    }

    fn initialize(self: &Rc<Self>) {
        if let Some(root) = detect_game() {
            self.set_game_root(root);
        } else {
            self.render_skins();
        }
    }

    fn choose_game_folder(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::builder()
            .title("Choose the War Thunder installation folder")
            .modal(true)
            .build();
        let ui = Rc::clone(self);
        dialog.select_folder(
            Some(&self.window),
            None::<&gtk::gio::Cancellable>,
            move |result| match result {
                Ok(folder) => {
                    let Some(path) = folder.path() else {
                        ui.show_error(
                            "Folder not found",
                            "The selected folder is not accessible locally.",
                        );
                        return;
                    };
                    match validate_game_root(&path) {
                        Ok(root) => ui.set_game_root(root),
                        Err(error) => ui.show_error("Invalid folder", &error),
                    }
                }
                Err(error) => {
                    if !error.matches(gtk::gio::IOErrorEnum::Cancelled) {
                        ui.show_error("Selection canceled", &error.to_string());
                    }
                }
            },
        );
    }

    fn set_game_root(self: &Rc<Self>, root: PathBuf) {
        self.state.borrow_mut().game_root = Some(root.clone());
        self.game_label
            .set_label(&format!("Game folder: {}", root.display()));
        self.open_button.set_sensitive(true);
        self.refresh_skins();
    }

    fn refresh_skins(self: &Rc<Self>) {
        let root = self.state.borrow().game_root.clone();
        let Some(root) = root else {
            self.state.borrow_mut().skins.clear();
            self.render_skins();
            self.status_label
                .set_label("Select your War Thunder installation.");
            return;
        };
        match installed_skins(&root) {
            Ok(skins) => {
                let count = skins.len();
                self.state.borrow_mut().skins = skins;
                self.render_skins();
                self.status_label
                    .set_label(&format!("{} installed skin(s) in UserSkins.", count));
            }
            Err(error) => self.show_error("Could not read skins", &error),
        }
    }

    fn render_skins(self: &Rc<Self>) {
        let (skins, query) = {
            let state = self.state.borrow();
            (state.skins.clone(), state.query.clone())
        };
        let query = query.to_lowercase();
        let visible: Vec<_> = skins
            .iter()
            .filter(|skin| skin.name.to_lowercase().contains(&query))
            .collect();

        while let Some(child) = self.skin_list.first_child() {
            self.skin_list.remove(&child);
        }
        if visible.is_empty() {
            let message = if skins.is_empty() {
                "No skins installed yet."
            } else {
                "No skins match this search."
            };
            let row = gtk::ListBoxRow::new();
            row.set_selectable(false);
            row.set_child(Some(
                &gtk::Label::builder()
                    .label(message)
                    .margin_top(18)
                    .margin_bottom(18)
                    .margin_start(18)
                    .margin_end(18)
                    .build(),
            ));
            self.skin_list.append(&row);
            return;
        }

        for skin in visible {
            let row = gtk::ListBoxRow::new();
            row.set_tooltip_text(Some("Open skin folder"));
            let path = skin.path.clone();
            let ui = Rc::downgrade(self);
            let click = gtk::GestureClick::new();
            click.set_button(gtk::gdk::BUTTON_PRIMARY);
            click.connect_pressed(move |_, n_press, _, _| {
                if n_press == 1 {
                    if let Some(ui) = ui.upgrade() {
                        ui.open_path(&path);
                    }
                }
            });
            row.add_controller(click);
            let labels = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(4)
                .margin_top(12)
                .margin_bottom(12)
                .margin_start(18)
                .margin_end(18)
                .build();
            labels.append(&gtk::Label::builder().label(&skin.name).xalign(0.0).build());
            labels.append(
                &gtk::Label::builder()
                    .label(skin.path.display().to_string())
                    .xalign(0.0)
                    .build(),
            );
            row.set_child(Some(&labels));
            self.skin_list.append(&row);
        }
    }

    fn open_user_skins(&self) {
        let root = self.state.borrow().game_root.clone();
        let Some(root) = root else {
            self.status_label
                .set_label("Select your War Thunder installation.");
            return;
        };
        match ensure_skins_root(&root) {
            Ok(path) => self.open_path(&path),
            Err(error) => self.show_error("Could not open UserSkins", &error),
        }
    }

    fn open_path(&self, path: &Path) {
        if let Err(error) = std::process::Command::new("xdg-open").arg(path).spawn() {
            self.show_error("Could not open the folder", &format!("xdg-open : {error}"));
        }
    }

    fn show_error(&self, title: &str, message: &str) {
        self.status_label.set_label(message);
        let dialog = adw::AlertDialog::new(Some(title), Some(message));
        dialog.add_response("close", "Close");
        dialog.set_close_response("close");
        dialog.set_default_response(Some("close"));
        dialog.present(Some(&self.window));
    }
}
