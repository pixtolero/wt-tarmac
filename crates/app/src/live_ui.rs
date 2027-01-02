use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
};

use adw::prelude::*;
use wt_tarmac_core::live::{is_trusted_url, FeedSort, LiveClient, LiveFeed, LiveSkin};

struct LiveState {
    query: String,
    sort: FeedSort,
    page: u32,
    /// Search and sort that produced `skins`; "Load more" must reuse them.
    shown_query: String,
    shown_sort: FeedSort,
    /// Identifies the latest request, so older answers are ignored.
    request: u64,
    skins: Vec<LiveSkin>,
    has_more: bool,
    loading: bool,
    downloading: bool,
}

impl Default for LiveState {
    fn default() -> Self {
        Self {
            query: String::new(),
            sort: FeedSort::Newest,
            page: 0,
            shown_query: String::new(),
            shown_sort: FeedSort::Newest,
            request: 0,
            skins: Vec::new(),
            has_more: false,
            loading: false,
            downloading: false,
        }
    }
}

struct PageRequest {
    id: u64,
    page: u32,
    query: String,
    sort: FeedSort,
}

impl LiveState {
    /// A new search replaces a pending request; "Load more" waits for it.
    fn start_request(&mut self, append: bool) -> Option<PageRequest> {
        if append && self.loading {
            return None;
        }
        self.loading = true;
        self.request += 1;
        let (page, query, sort) = if append {
            (self.page + 1, self.shown_query.clone(), self.shown_sort)
        } else {
            (0, self.query.clone(), self.sort)
        };
        Some(PageRequest {
            id: self.request,
            page,
            query,
            sort,
        })
    }

    fn apply_page(&mut self, request: PageRequest, feed: LiveFeed) {
        if request.page > 0 {
            self.skins.extend(feed.skins);
        } else {
            self.skins = feed.skins;
        }
        self.page = request.page;
        self.shown_query = request.query;
        self.shown_sort = request.sort;
        self.has_more = feed.has_more;
    }
}

const THUMBNAIL_WIDTH: i32 = 240;
const THUMBNAIL_HEIGHT: i32 = 135;
const THUMBNAIL_WORKERS: usize = 4;

type ThumbnailResult = Result<gtk::gdk::Texture, String>;
type ThumbnailJob = (String, futures_channel::oneshot::Sender<ThumbnailResult>);

#[derive(Default)]
struct Thumbnails {
    loaded: HashMap<String, gtk::gdk::Texture>,
    /// Pictures waiting for an image that is being downloaded.
    waiting: HashMap<String, Vec<gtk::Picture>>,
}

fn start_thumbnail_workers() -> mpsc::Sender<ThumbnailJob> {
    let (sender, receiver) = mpsc::channel::<ThumbnailJob>();
    let receiver = Arc::new(Mutex::new(receiver));
    for _ in 0..THUMBNAIL_WORKERS {
        let receiver = Arc::clone(&receiver);
        std::thread::spawn(move || {
            let client = LiveClient::new();
            loop {
                let job = receiver.lock().map(|receiver| receiver.recv());
                let Ok(Ok((url, reply))) = job else {
                    break;
                };
                let _ = reply.send(load_thumbnail(&client, &url));
            }
        });
    }
    sender
}

fn load_thumbnail(client: &LiveClient, url: &str) -> ThumbnailResult {
    let bytes = gtk::glib::Bytes::from_owned(client.fetch_image(url)?);
    decode_thumbnail(&bytes)
}

/// Scales while decoding, so large screenshots do not fill the memory.
fn decode_thumbnail(bytes: &gtk::glib::Bytes) -> ThumbnailResult {
    let stream = gtk::gio::MemoryInputStream::from_bytes(bytes);
    let pixbuf = gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(
        &stream,
        THUMBNAIL_WIDTH,
        THUMBNAIL_HEIGHT,
        true,
        None::<&gtk::gio::Cancellable>,
    )
    .map_err(|error| format!("Could not read the image: {error}"))?;
    Ok(gtk::gdk::Texture::for_pixbuf(&pixbuf))
}

struct LiveUi {
    window: adw::ApplicationWindow,
    game_root: Option<PathBuf>,
    search_entry: gtk::SearchEntry,
    sort_dropdown: gtk::DropDown,
    refresh_button: gtk::Button,
    skin_list: gtk::ListBox,
    load_more_button: gtk::Button,
    status_label: gtk::Label,
    state: RefCell<LiveState>,
    on_installed: Rc<dyn Fn()>,
    thumbnails: RefCell<Thumbnails>,
    thumbnail_jobs: mpsc::Sender<ThumbnailJob>,
}

pub fn build_window(
    application: &adw::Application,
    game_root: Option<PathBuf>,
    on_installed: Rc<dyn Fn()>,
) {
    let ui = Rc::new(LiveUi::new(application, game_root, on_installed));
    ui.connect_actions();
    ui.window.present();
    ui.fetch_page(false);
}

impl LiveUi {
    fn new(
        application: &adw::Application,
        game_root: Option<PathBuf>,
        on_installed: Rc<dyn Fn()>,
    ) -> Self {
        let window = adw::ApplicationWindow::builder()
            .application(application)
            .title("WT Live skins")
            .default_width(1000)
            .default_height(700)
            .build();
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new(
            "WT Live",
            "Public War Thunder skins",
        )));

        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(14)
            .margin_top(20)
            .margin_bottom(20)
            .margin_start(20)
            .margin_end(20)
            .build();
        let heading = gtk::Label::builder()
            .label("Browse WT Live skins")
            .xalign(0.0)
            .build();
        heading.add_css_class("title-2");
        content.append(&heading);

        let controls = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .build();
        let search_entry = gtk::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Search skins"));
        search_entry.set_hexpand(true);
        controls.append(&search_entry);
        let sort_model = gtk::StringList::new(&["Newest", "Most downloaded", "Rating", "Comments"]);
        let sort_dropdown = gtk::DropDown::new(Some(sort_model), None::<&gtk::Expression>);
        controls.append(&sort_dropdown);
        let refresh_button = gtk::Button::with_label("Refresh");
        controls.append(&refresh_button);
        content.append(&controls);

        let skin_list = gtk::ListBox::new();
        skin_list.set_selection_mode(gtk::SelectionMode::None);
        skin_list.add_css_class("boxed-list");
        let scrolled_list = gtk::ScrolledWindow::builder()
            .child(&skin_list)
            .vexpand(true)
            .build();
        content.append(&scrolled_list);

        let actions = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .build();
        let load_more_button = gtk::Button::with_label("Load more");
        load_more_button.set_sensitive(false);
        actions.append(&load_more_button);
        content.append(&actions);

        let status_label = gtk::Label::builder()
            .label("Loading WT Live skins…")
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
            window,
            game_root,
            search_entry,
            sort_dropdown,
            refresh_button,
            skin_list,
            load_more_button,
            status_label,
            state: RefCell::new(LiveState::default()),
            on_installed,
            thumbnails: RefCell::new(Thumbnails::default()),
            thumbnail_jobs: start_thumbnail_workers(),
        }
    }

    fn connect_actions(self: &Rc<Self>) {
        let ui = Rc::clone(self);
        self.search_entry.connect_search_changed(move |entry| {
            ui.state.borrow_mut().query = entry.text().to_string();
        });

        let ui = Rc::clone(self);
        self.refresh_button
            .connect_clicked(move |_| ui.fetch_page(false));

        let ui = Rc::clone(self);
        self.search_entry.connect_activate(move |entry| {
            ui.state.borrow_mut().query = entry.text().to_string();
            ui.fetch_page(false);
        });

        let ui = Rc::clone(self);
        self.sort_dropdown.connect_selected_notify(move |dropdown| {
            ui.state.borrow_mut().sort = sort_from_selected(dropdown.selected());
            ui.fetch_page(false);
        });

        let ui = Rc::clone(self);
        self.load_more_button
            .connect_clicked(move |_| ui.fetch_page(true));
    }

    fn fetch_page(self: &Rc<Self>, append: bool) {
        let Some(request) = self.state.borrow_mut().start_request(append) else {
            return;
        };
        self.load_more_button.set_sensitive(false);
        self.status_label.set_label("Loading WT Live skins…");
        let (sender, receiver) = futures_channel::oneshot::channel();
        let ui = Rc::downgrade(self);
        let (page, query, sort) = (request.page, request.query.clone(), request.sort);
        std::mem::drop(gtk::glib::spawn_future_local(async move {
            if let Ok(result) = receiver.await {
                if let Some(ui) = ui.upgrade() {
                    ui.finish_fetch(result, request);
                }
            }
        }));
        std::thread::spawn(move || {
            let result = LiveClient::new().fetch_feed(page, sort, &query, None);
            let _ = sender.send(result);
        });
    }

    fn finish_fetch(self: &Rc<Self>, result: Result<LiveFeed, String>, request: PageRequest) {
        if request.id != self.state.borrow().request {
            return;
        }
        self.state.borrow_mut().loading = false;
        match result {
            Ok(feed) => {
                self.state.borrow_mut().apply_page(request, feed);
                let count = self.state.borrow().skins.len();
                self.render_skins();
                self.status_label
                    .set_label(&format!("{count} WT Live skin(s) loaded."));
            }
            Err(error) => {
                self.status_label.set_label(&error);
            }
        }
        self.load_more_button
            .set_sensitive(self.state.borrow().has_more);
    }

    fn render_skins(self: &Rc<Self>) {
        let skins = self.state.borrow().skins.clone();
        // The old rows are about to be removed.
        for pictures in self.thumbnails.borrow_mut().waiting.values_mut() {
            pictures.clear();
        }
        while let Some(child) = self.skin_list.first_child() {
            self.skin_list.remove(&child);
        }
        if skins.is_empty() {
            let row = gtk::ListBoxRow::new();
            row.set_selectable(false);
            row.set_child(Some(
                &gtk::Label::builder()
                    .label("No WT Live skins found.")
                    .margin_top(18)
                    .margin_bottom(18)
                    .margin_start(18)
                    .margin_end(18)
                    .build(),
            ));
            self.skin_list.append(&row);
            return;
        }
        for skin in skins {
            self.skin_list.append(&self.skin_row(skin));
        }
    }

    fn skin_row(self: &Rc<Self>, skin: LiveSkin) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::new();
        row.set_selectable(false);
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(7)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(16)
            .margin_end(16)
            .build();
        let title = gtk::Label::builder()
            .label(&skin.title)
            .xalign(0.0)
            .wrap(true)
            .build();
        title.add_css_class("title-3");
        content.append(&title);
        let creator = if skin.creator.is_empty() {
            "Unknown author".to_owned()
        } else {
            skin.creator.clone()
        };
        let metadata = format!(
            "{} · {} downloads · {} likes{}",
            creator,
            skin.downloads,
            skin.likes,
            if skin.publication_date.is_empty() {
                String::new()
            } else {
                format!(" · {}", skin.publication_date)
            }
        );
        content.append(
            &gtk::Label::builder()
                .label(&metadata)
                .xalign(0.0)
                .wrap(true)
                .build(),
        );
        if !skin.description.is_empty() {
            content.append(
                &gtk::Label::builder()
                    .label(&skin.description)
                    .xalign(0.0)
                    .wrap(true)
                    .max_width_chars(70)
                    .build(),
            );
        }
        let actions = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(8)
            .build();
        let open_button = gtk::Button::with_label("Open on WT Live");
        let post_url = skin.post_url.clone();
        open_button.connect_clicked(move |_| open_url(&post_url));
        actions.append(&open_button);
        let download_button = gtk::Button::with_label("Download & install");
        download_button.set_sensitive(
            self.game_root.is_some()
                && skin.download_url.is_some()
                && !self.state.borrow().downloading,
        );
        let ui = Rc::downgrade(self);
        let downloaded_skin = skin.clone();
        download_button.connect_clicked(move |button| {
            button.set_sensitive(false);
            if let Some(ui) = ui.upgrade() {
                ui.download_skin(downloaded_skin.clone());
            }
        });
        actions.append(&download_button);
        content.append(&actions);
        content.set_hexpand(true);
        let layout = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .build();
        if let Some(url) = &skin.thumbnail_url {
            layout.append(&self.thumbnail(url));
        }
        layout.append(&content);
        row.set_child(Some(&layout));
        row
    }

    fn thumbnail(self: &Rc<Self>, url: &str) -> gtk::Picture {
        let picture = gtk::Picture::builder()
            .width_request(THUMBNAIL_WIDTH)
            .height_request(THUMBNAIL_HEIGHT)
            .content_fit(gtk::ContentFit::Contain)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Start)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(16)
            .build();
        let mut thumbnails = self.thumbnails.borrow_mut();
        if let Some(texture) = thumbnails.loaded.get(url) {
            picture.set_paintable(Some(texture));
            return picture;
        }
        if let Some(pictures) = thumbnails.waiting.get_mut(url) {
            pictures.push(picture.clone());
            return picture;
        }
        thumbnails
            .waiting
            .insert(url.to_owned(), vec![picture.clone()]);
        let (sender, receiver) = futures_channel::oneshot::channel();
        let ui = Rc::downgrade(self);
        let key = url.to_owned();
        std::mem::drop(gtk::glib::spawn_future_local(async move {
            if let Ok(result) = receiver.await {
                if let Some(ui) = ui.upgrade() {
                    ui.finish_thumbnail(key, result);
                }
            }
        }));
        let _ = self.thumbnail_jobs.send((url.to_owned(), sender));
        picture
    }

    fn finish_thumbnail(&self, url: String, result: ThumbnailResult) {
        let mut thumbnails = self.thumbnails.borrow_mut();
        let pictures = thumbnails.waiting.remove(&url).unwrap_or_default();
        match result {
            Ok(texture) => {
                for picture in pictures {
                    picture.set_paintable(Some(&texture));
                }
                thumbnails.loaded.insert(url, texture);
            }
            // The row stays usable without its image; a later search retries.
            Err(error) => eprintln!("{error}"),
        }
    }

    fn download_skin(self: &Rc<Self>, skin: LiveSkin) {
        if self.state.borrow().downloading {
            return;
        }
        let Some(game_root) = self.game_root.clone() else {
            self.status_label.set_label(
                "Choose your War Thunder installation in WT Tarmac before installing a skin.",
            );
            return;
        };
        self.state.borrow_mut().downloading = true;
        self.status_label
            .set_label(&format!("Downloading and installing {}…", skin.title));
        let (sender, receiver) = futures_channel::oneshot::channel();
        let ui = Rc::downgrade(self);
        std::mem::drop(gtk::glib::spawn_future_local(async move {
            if let Ok(result) = receiver.await {
                if let Some(ui) = ui.upgrade() {
                    ui.finish_download(result);
                }
            }
        }));
        std::thread::spawn(move || {
            let result = LiveClient::new().download_and_install(&game_root, &skin);
            let _ = sender.send(result);
        });
    }

    fn finish_download(self: &Rc<Self>, result: Result<PathBuf, String>) {
        self.state.borrow_mut().downloading = false;
        match result {
            Ok(path) => {
                self.status_label
                    .set_label(&format!("Installed skin in {}.", path.display()));
                (self.on_installed)();
            }
            Err(error) => {
                self.status_label.set_label(&error);
                let dialog = adw::AlertDialog::new(Some("Could not install skin"), Some(&error));
                dialog.add_response("close", "Close");
                dialog.set_close_response("close");
                dialog.present(Some(&self.window));
            }
        }
        self.render_skins();
    }
}

fn sort_from_selected(selected: u32) -> FeedSort {
    match selected {
        1 => FeedSort::Downloads,
        2 => FeedSort::Rating,
        3 => FeedSort::Comments,
        _ => FeedSort::Newest,
    }
}

fn open_url(url: &str) {
    if !is_trusted_url(url) {
        return;
    }
    if let Err(error) = std::process::Command::new("xdg-open").arg(url).spawn() {
        eprintln!("Could not open WT Live: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_feed() -> LiveFeed {
        LiveFeed {
            skins: Vec::new(),
            has_more: true,
        }
    }

    #[test]
    fn load_more_keeps_the_search_that_is_displayed() {
        let mut state = LiveState {
            query: "tiger".to_owned(),
            ..LiveState::default()
        };
        let first = state.start_request(false).unwrap();
        state.apply_page(first, empty_feed());
        state.loading = false;
        state.query = "spitfire".to_owned();

        let next = state.start_request(true).unwrap();

        assert_eq!((next.page, next.query.as_str()), (1, "tiger"));
    }

    #[test]
    fn a_new_sort_replaces_a_pending_request() {
        let mut state = LiveState::default();
        let first = state.start_request(false).unwrap();
        state.sort = FeedSort::Rating;

        let second = state.start_request(false).unwrap();

        assert_ne!(first.id, second.id);
        assert_eq!(second.sort, FeedSort::Rating);
        assert!(state.start_request(true).is_none());
    }
}
