use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::Value;
use url::Url;
use zip::ZipArchive;

use crate::skins::ensure_skins_root;

pub const WT_LIVE_BASE: &str = "https://live.warthunder.com";
pub const WT_LIVE_FEED_API: &str = "https://live.warthunder.com/api/feed/get_regular/";
pub const FEED_PAGE_SIZE: usize = 25;

// Downloads have no overall deadline: only a stalled connection times out.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const FEED_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 8;
const MAX_DOWNLOAD_SIZE: u64 = 4 * 1024 * 1024 * 1024;
const MAX_PACK_ENTRIES: usize = 20_000;
const MAX_UNPACKED_SIZE: u64 = 2 * 1024 * 1024 * 1024;
const MAX_IMAGE_SIZE: u64 = 10 * 1024 * 1024;
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 WT-Tarmac/0.1";
const TRUSTED_DOMAINS: &[&str] = &[
    "warthunder.com",
    "gaijin.net",
    "gaijinent.com",
    "gaijincdn.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FeedSort {
    #[default]
    Newest,
    Downloads,
    Rating,
    Comments,
}

impl FeedSort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Newest => "created",
            Self::Downloads => "downloads",
            Self::Rating => "rating",
            Self::Comments => "comments",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveSkin {
    pub id: String,
    pub lang_group: u64,
    pub title: String,
    pub creator: String,
    pub description: String,
    pub post_url: String,
    pub download_url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub images: Vec<String>,
    pub downloads: u64,
    pub likes: u64,
    pub publication_date: String,
    pub file_name: String,
    pub file_size: u64,
    pub pbr_ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveFeed {
    pub skins: Vec<LiveSkin>,
    pub has_more: bool,
}

pub struct LiveClient {
    agent: ureq::Agent,
}

impl Default for LiveClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveClient {
    pub fn new() -> Self {
        Self {
            agent: build_agent(IDLE_TIMEOUT),
        }
    }

    pub fn fetch_feed(
        &self,
        page: u32,
        sort: FeedSort,
        search: &str,
        vehicle: Option<&str>,
    ) -> Result<LiveFeed, String> {
        if let Some(vehicle) = vehicle {
            if !valid_vehicle(vehicle) {
                return Err("Invalid vehicle filter.".to_owned());
            }
        }
        let page = page.min(1000).to_string();
        let mut form = vec![
            ("content", "camouflage"),
            ("sort", sort.as_str()),
            ("page", page.as_str()),
        ];
        if !search.trim().is_empty() {
            form.push(("searchString", search.trim()));
        }
        if let Some(vehicle) = vehicle {
            form.push(("vehicle", vehicle));
        }
        let response = self
            .agent
            .post(WT_LIVE_FEED_API)
            .timeout(FEED_TIMEOUT)
            .set("User-Agent", USER_AGENT)
            .set("Accept", "application/json, text/plain, */*")
            .set("Accept-Language", "en-US,en;q=0.9")
            .set("Referer", "https://live.warthunder.com/feed/camouflages/")
            .set("X-Requested-With", "XMLHttpRequest")
            .set("Origin", WT_LIVE_BASE)
            .send_form(&form)
            .map_err(|error| format!("WT Live request failed: {error}"))?;
        let value = response
            .into_json::<Value>()
            .map_err(|error| format!("WT Live returned invalid JSON: {error}"))?;
        parse_feed(value)
    }

    pub fn download_and_install(
        &self,
        game_root: &Path,
        skin: &LiveSkin,
    ) -> Result<PathBuf, String> {
        let url = skin
            .download_url
            .as_deref()
            .ok_or_else(|| "This skin does not have an official download link.".to_owned())?;
        self.download_and_install_from(game_root, url, &skin.title)
    }

    pub fn download_and_install_from(
        &self,
        game_root: &Path,
        url: &str,
        title: &str,
    ) -> Result<PathBuf, String> {
        ensure_skins_root(game_root)?;
        let temporary = tempfile::tempdir()
            .map_err(|error| format!("Could not create a temporary folder: {error}"))?;
        let archive = temporary.path().join("skin.zip");
        self.download_archive(url, &archive)?;
        install_archive(game_root, &archive, title)
    }

    /// Downloads a feed image from an official host.
    pub fn fetch_image(&self, url: &str) -> Result<Vec<u8>, String> {
        let mut current = parse_trusted_url(url)?;
        for _ in 0..=MAX_REDIRECTS {
            let response = self
                .agent
                .get(current.as_str())
                .timeout(FEED_TIMEOUT)
                .set("User-Agent", USER_AGENT)
                .set("Referer", "https://live.warthunder.com/feed/camouflages/")
                .call()
                .map_err(|error| format!("Could not load the image: {error}"))?;
            if (300..400).contains(&response.status()) {
                let location = response
                    .header("Location")
                    .ok_or_else(|| "Image redirected without a link.".to_owned())?;
                let next = current
                    .join(location)
                    .map_err(|error| format!("Invalid image redirect: {error}"))?;
                current = parse_trusted_url(next.as_str())?;
                continue;
            }
            let mut bytes = Vec::new();
            response
                .into_reader()
                .take(MAX_IMAGE_SIZE + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| format!("Could not load the image: {error}"))?;
            if bytes.len() as u64 > MAX_IMAGE_SIZE {
                return Err("Image is too large.".to_owned());
            }
            return Ok(bytes);
        }
        Err("Too many image redirects.".to_owned())
    }

    fn download_archive(&self, url: &str, destination: &Path) -> Result<(), String> {
        let mut current = parse_trusted_url(url)?;
        for redirect_count in 0..=MAX_REDIRECTS {
            let response = match self
                .agent
                .get(current.as_str())
                .set("User-Agent", USER_AGENT)
                .set("Accept", "application/zip, application/octet-stream, */*")
                .set("Accept-Encoding", "identity")
                .set("Referer", "https://live.warthunder.com/feed/camouflages/")
                .call()
            {
                Ok(response) => response,
                Err(ureq::Error::Status(_, response)) => response,
                Err(error) => return Err(format!("WT Live download failed: {error}")),
            };
            let status = response.status();
            if (300..400).contains(&status) {
                if redirect_count == MAX_REDIRECTS {
                    return Err("WT Live sent too many download redirects.".to_owned());
                }
                let location = response
                    .header("Location")
                    .ok_or_else(|| "WT Live redirected without a download link.".to_owned())?;
                current = current
                    .join(location)
                    .map_err(|error| format!("Invalid download redirect: {error}"))?;
                continue;
            }
            if !(200..300).contains(&status) {
                return Err(format!("WT Live could not serve the file (HTTP {status})."));
            }
            let content_type = response
                .header("Content-Type")
                .unwrap_or_default()
                .to_ascii_lowercase();
            if content_type.contains("text/html") {
                return Err("WT Live returned a page instead of the ZIP.".to_owned());
            }
            let expected = response
                .header("Content-Length")
                .and_then(|value| value.parse::<u64>().ok());
            if expected.is_some_and(|length| length > MAX_DOWNLOAD_SIZE) {
                return Err("Download archive exceeds 4 GB.".to_owned());
            }
            let mut reader = response.into_reader();
            let mut file = File::create(destination)
                .map_err(|error| format!("Could not create the download: {error}"))?;
            let mut buffer = [0_u8; 64 * 1024];
            let mut total = 0_u64;
            loop {
                let count = reader
                    .read(&mut buffer)
                    .map_err(|error| format!("The download stopped: {error}"))?;
                if count == 0 {
                    break;
                }
                total = total
                    .checked_add(count as u64)
                    .ok_or_else(|| "Download archive is too large.".to_owned())?;
                if total > MAX_DOWNLOAD_SIZE {
                    return Err("Download archive exceeds 4 GB.".to_owned());
                }
                file.write_all(&buffer[..count])
                    .map_err(|error| format!("Could not save the download: {error}"))?;
            }
            if total == 0 || expected.is_some_and(|length| length != total) {
                return Err("The download was incomplete.".to_owned());
            }
            return Ok(());
        }
        Err("WT Live sent too many download redirects.".to_owned())
    }
}

fn build_agent(idle_timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(idle_timeout)
        .timeout_write(idle_timeout)
        .build()
}

pub fn is_trusted_url(value: &str) -> bool {
    trusted_url(value).is_some()
}

pub fn parse_feed(value: Value) -> Result<LiveFeed, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "WT Live response is not a JSON object.".to_owned())?;
    if object.get("status").and_then(Value::as_str) == Some("ERR") {
        let message = object
            .get("msg")
            .and_then(Value::as_str)
            .unwrap_or("Unknown WT Live error");
        return Err(format!("WT Live returned an error: {message}"));
    }
    let data = object
        .get("data")
        .and_then(Value::as_object)
        .ok_or_else(|| "WT Live response has no data object.".to_owned())?;
    let items = data
        .get("list")
        .and_then(Value::as_array)
        .ok_or_else(|| "WT Live response has no data.list array.".to_owned())?;
    let mut skins = Vec::new();
    for item in items {
        let Some(item) = item.as_object() else {
            continue;
        };
        let Some(lang_group) = item.get("lang_group").and_then(as_u64) else {
            continue;
        };
        if lang_group == 0 {
            continue;
        }
        let file = item.get("file").and_then(Value::as_object);
        let file_name = file
            .and_then(|file| file.get("name"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let description = plain_text(
            item.get("description")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        );
        let title = skin_title(&file_name, &description);
        let creator = item
            .get("author")
            .and_then(Value::as_object)
            .and_then(|author| {
                author
                    .get("nickname")
                    .or_else(|| author.get("nick"))
                    .and_then(Value::as_str)
            })
            .unwrap_or_default()
            .to_owned();
        let language = item
            .get("language")
            .and_then(Value::as_str)
            .filter(|language| {
                !language.is_empty()
                    && language.chars().all(|character| {
                        character.is_ascii_alphanumeric() || "_-".contains(character)
                    })
            })
            .unwrap_or("en");
        let images = item
            .get("images")
            .and_then(Value::as_array)
            .map(|images| {
                images
                    .iter()
                    .filter_map(|image| image.get("src").and_then(Value::as_str))
                    .filter_map(|source| resolve_trusted_url(WT_LIVE_BASE, source))
                    .take(16)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let download_url = file
            .and_then(|file| file.get("link"))
            .and_then(Value::as_str)
            .and_then(|link| resolve_trusted_url(WT_LIVE_BASE, link));
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| lang_group.to_string());
        skins.push(LiveSkin {
            id,
            lang_group,
            title,
            creator,
            description,
            post_url: format!("{WT_LIVE_BASE}/post/{lang_group}/{language}/"),
            download_url,
            thumbnail_url: images.first().cloned(),
            images,
            downloads: item.get("downloads").and_then(as_u64).unwrap_or(0),
            likes: item.get("likes").and_then(as_u64).unwrap_or(0),
            publication_date: publication_date(item.get("created")),
            file_size: file
                .and_then(|file| file.get("size"))
                .and_then(as_u64)
                .unwrap_or(0),
            file_name,
            pbr_ready: item
                .get("pbr_ready")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    }
    let has_more = skins.len() >= FEED_PAGE_SIZE;
    Ok(LiveFeed { skins, has_more })
}

pub fn install_archive(
    game_root: &Path,
    archive_path: &Path,
    title: &str,
) -> Result<PathBuf, String> {
    let root = ensure_skins_root(game_root)?;
    let file = File::open(archive_path)
        .map_err(|error| format!("Could not open the downloaded archive: {error}"))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|error| format!("WT Live did not return a readable ZIP archive: {error}"))?;
    let entries = read_archive_entries(&mut archive)?;
    let wrapper = archive_wrapper(&entries);
    let destination = create_unique_folder(&root, &safe_folder_name(title))?;
    match extract_entries(&mut archive, &entries, wrapper.as_deref(), &destination) {
        Ok(()) => Ok(destination),
        Err(error) => {
            let _ = fs::remove_dir_all(&destination);
            Err(error)
        }
    }
}

fn trusted_url(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || !matches!(url.port(), None | Some(443))
    {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    let trusted = TRUSTED_DOMAINS.iter().any(|domain| {
        host == *domain
            || host
                .strip_suffix(domain)
                .is_some_and(|prefix| prefix.ends_with('.'))
    });
    trusted.then(|| url.to_string())
}

fn parse_trusted_url(value: &str) -> Result<Url, String> {
    let normalized = trusted_url(value)
        .ok_or_else(|| "This download is not on an official WT Live host.".to_owned())?;
    Url::parse(&normalized).map_err(|error| format!("Invalid download URL: {error}"))
}

fn resolve_trusted_url(base: &str, value: &str) -> Option<String> {
    let base = Url::parse(base).ok()?;
    let url = base.join(value).ok()?;
    trusted_url(url.as_str())
}

fn valid_vehicle(vehicle: &str) -> bool {
    !vehicle.is_empty()
        && vehicle.len() <= 140
        && vehicle != "any"
        && vehicle
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character))
}

fn as_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|value| value.parse::<u64>().ok()))
}

fn publication_date(value: Option<&Value>) -> String {
    if let Some(value) = value.and_then(Value::as_str) {
        return value.to_owned();
    }
    let Some(seconds) = value.and_then(as_u64) else {
        return String::new();
    };
    let Ok(seconds) = i64::try_from(seconds) else {
        return String::new();
    };
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn plain_text(value: &str) -> String {
    let mut text = String::new();
    let mut inside_tag = false;
    for character in value.chars() {
        match character {
            '<' => inside_tag = true,
            '>' if inside_tag => inside_tag = false,
            _ if !inside_tag => text.push(character),
            _ => {}
        }
    }
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn skin_title(file_name: &str, description: &str) -> String {
    let without_extension = if file_name.len() >= 4
        && file_name.as_bytes()[file_name.len() - 4..].eq_ignore_ascii_case(b".zip")
    {
        &file_name[..file_name.len() - 4]
    } else {
        file_name
    };
    let title = without_extension.replace('_', " ");
    let title = title.trim();
    if !title.is_empty() {
        return title.to_owned();
    }
    let description = description.chars().take(80).collect::<String>();
    if description.is_empty() {
        "Untitled Skin".to_owned()
    } else {
        description
    }
}

#[derive(Debug)]
struct ArchiveEntry {
    index: usize,
    name: String,
    is_dir: bool,
    size: u64,
}

fn read_archive_entries(archive: &mut ZipArchive<File>) -> Result<Vec<ArchiveEntry>, String> {
    if archive.len() > MAX_PACK_ENTRIES {
        return Err(format!(
            "Archive contains more than {MAX_PACK_ENTRIES} entries."
        ));
    }
    let mut entries = Vec::new();
    let mut kinds = HashMap::new();
    let mut total_size = 0_u64;
    let mut has_blk = false;
    let mut has_texture = false;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| format!("Could not read the ZIP index: {error}"))?;
        let raw_name = entry.name().to_owned();
        if raw_name.len() > 2048 {
            return Err("Archive path is too long.".to_owned());
        }
        let is_symlink = entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000);
        if is_symlink {
            return Err("Linked entries are not allowed in a skin archive.".to_owned());
        }
        let is_dir = entry.is_dir() || raw_name.replace('\\', "/").ends_with('/');
        let name = normalize_archive_path(&raw_name)?;
        let key = name.to_lowercase();
        if kinds.insert(key, is_dir).is_some() {
            return Err("Archive contains duplicate paths.".to_owned());
        }
        let size = if is_dir { 0 } else { entry.size() };
        total_size = total_size
            .checked_add(size)
            .ok_or_else(|| "Archive is too large.".to_owned())?;
        if total_size > MAX_UNPACKED_SIZE {
            return Err("Archive exceeds the 2 GB unpacked installation limit.".to_owned());
        }
        if !is_dir {
            has_blk |= has_extension(&name, &["blk"]);
            has_texture |= has_extension(&name, &["dds", "tga", "png"]);
        }
        entries.push(ArchiveEntry {
            index,
            name,
            is_dir,
            size,
        });
    }
    if !has_blk || !has_texture {
        return Err("A skin needs a .blk file and a DDS, TGA or PNG texture.".to_owned());
    }
    for entry in &entries {
        let parts = entry.name.split('/').collect::<Vec<_>>();
        for end in 1..parts.len() {
            let ancestor = parts[..end].join("/").to_lowercase();
            if kinds.get(&ancestor) == Some(&false) {
                return Err("A ZIP file is also used as a folder.".to_owned());
            }
        }
    }
    Ok(entries)
}

fn normalize_archive_path(raw_name: &str) -> Result<String, String> {
    if raw_name.is_empty() || raw_name.starts_with('/') || raw_name.starts_with('\\') {
        return Err("Unsafe archive path.".to_owned());
    }
    let replaced = raw_name.replace('\\', "/");
    let without_trailing = replaced.strip_suffix('/').unwrap_or(&replaced);
    if without_trailing.is_empty()
        || without_trailing.ends_with('/')
        || without_trailing.contains("//")
    {
        return Err("Unsafe archive path.".to_owned());
    }
    let parts = without_trailing.split('/').collect::<Vec<_>>();
    if parts.len() > 64 {
        return Err("Archive folders are nested too deeply.".to_owned());
    }
    for part in &parts {
        if part.is_empty()
            || *part == "."
            || *part == ".."
            || part.ends_with('.')
            || part.ends_with(' ')
            || part
                .chars()
                .any(|character| character.is_control() || "<>:\"|?*".contains(character))
            || reserved_windows_name(part)
        {
            return Err("Unsafe archive path.".to_owned());
        }
    }
    Ok(parts.join("/"))
}

fn reserved_windows_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let Some(prefix) = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
    else {
        return false;
    };
    matches!(prefix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
}

fn has_extension(name: &str, extensions: &[&str]) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name);
    let Some((_, extension)) = file.rsplit_once('.') else {
        return false;
    };
    extensions
        .iter()
        .any(|candidate| extension.eq_ignore_ascii_case(candidate))
}

fn archive_wrapper(entries: &[ArchiveEntry]) -> Option<String> {
    let files = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .collect::<Vec<_>>();
    let first = files.first()?;
    let mut parts = first.name.split('/');
    let wrapper = parts.next()?;
    parts.next()?;
    if files.iter().any(|entry| {
        let mut parts = entry.name.split('/');
        parts.next() != Some(wrapper) || parts.next().is_none()
    }) {
        return None;
    }
    Some(wrapper.to_owned())
}

fn safe_folder_name(title: &str) -> String {
    let name = title
        .chars()
        .map(|character| {
            if character.is_control() || "<>:\"/\\|?*".contains(character) {
                '_'
            } else {
                character
            }
        })
        .take(120)
        .collect::<String>();
    let name = name.trim().trim_end_matches(['.', ' ']).trim();
    if name.is_empty() || name == "." || name == ".." {
        "Untitled Skin".to_owned()
    } else {
        name.to_owned()
    }
}

fn create_unique_folder(root: &Path, base: &str) -> Result<PathBuf, String> {
    for counter in 0.. {
        let name = if counter == 0 {
            base.to_owned()
        } else {
            format!("{base} ({})", counter + 1)
        };
        let path = root.join(name);
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Could not create the skin folder: {error}")),
        }
    }
    Err("Could not allocate a skin folder.".to_owned())
}

fn extract_entries(
    archive: &mut ZipArchive<File>,
    entries: &[ArchiveEntry],
    wrapper: Option<&str>,
    destination: &Path,
) -> Result<(), String> {
    let mut extracted_size = 0_u64;
    for entry in entries {
        let relative = if let Some(wrapper) = wrapper {
            if entry.name == wrapper {
                continue;
            }
            entry
                .name
                .strip_prefix(wrapper)
                .and_then(|name| name.strip_prefix('/'))
                .ok_or_else(|| "Archive entry is outside its skin folder.".to_owned())?
        } else {
            entry.name.as_str()
        };
        if relative.is_empty() {
            continue;
        }
        let target = destination.join(relative);
        if entry.is_dir {
            fs::create_dir_all(&target)
                .map_err(|error| format!("Could not create an archive folder: {error}"))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create an archive folder: {error}"))?;
        }
        let source = archive
            .by_index(entry.index)
            .map_err(|error| format!("Could not read an archive entry: {error}"))?;
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| format!("Could not create an installed file: {error}"))?;
        let copied = io::copy(&mut source.take(entry.size.saturating_add(1)), &mut output)
            .map_err(|error| format!("Could not extract an archive entry: {error}"))?;
        extracted_size = extracted_size
            .checked_add(copied)
            .ok_or_else(|| "Archive is too large.".to_owned())?;
        if extracted_size > MAX_UNPACKED_SIZE {
            return Err("Archive exceeds the 2 GB unpacked installation limit.".to_owned());
        }
        if copied != entry.size {
            return Err("The extracted archive entry does not match its declared size.".to_owned());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::FileOptions;

    fn game_directory(temp: &tempfile::TempDir) -> PathBuf {
        let game = temp.path().join("War Thunder");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("aces.exe"), b"game").unwrap();
        game
    }

    fn write_archive(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        for (name, contents) in entries {
            writer.start_file(*name, FileOptions::default()).unwrap();
            writer.write_all(contents).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn a_slow_but_active_transfer_outlasts_the_idle_timeout() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n")
                .unwrap();
            for _ in 0..8 {
                std::thread::sleep(Duration::from_millis(200));
                stream.write_all(b"x").unwrap();
            }
        });
        let mut body = Vec::new();
        build_agent(Duration::from_secs(1))
            .get(&format!("http://{address}/"))
            .call()
            .unwrap()
            .into_reader()
            .read_to_end(&mut body)
            .unwrap();
        server.join().unwrap();
        assert_eq!(body.len(), 8);
    }

    #[test]
    fn trusts_only_official_https_hosts() {
        assert!(is_trusted_url("https://live.warthunder.com/files/skin.zip"));
        assert!(is_trusted_url("https://gaijincdn.com/skin.zip"));
        assert!(!is_trusted_url("http://live.warthunder.com/skin.zip"));
        assert!(!is_trusted_url(
            "https://warthunder.com.evil.example/skin.zip"
        ));
        assert!(!is_trusted_url("https://user@live.warthunder.com/skin.zip"));
        assert!(!is_trusted_url("https://live.warthunder.com:444/skin.zip"));
    }

    #[test]
    fn parses_feed_items_and_drops_untrusted_downloads() {
        let value = serde_json::json!({
            "status": "OK",
            "data": {
                "list": [
                    {
                        "id": 42,
                        "lang_group": 42,
                        "language": "en",
                        "file": {
                            "name": "My_Skin.zip",
                            "link": "https://live.warthunder.com/files/skin.zip",
                            "size": "1234"
                        },
                        "images": [{"src": "//live.warthunder.com/image.jpg"}],
                        "author": {"nickname": "Artist"},
                        "downloads": "12",
                        "likes": 3,
                        "created": 1_704_067_200,
                        "description": "<b>A skin</b>",
                        "pbr_ready": true
                    },
                    {
                        "lang_group": 43,
                        "file": {"name": "Unsafe.zip", "link": "https://example.com/skin.zip"}
                    }
                ]
            }
        });
        let feed = parse_feed(value).unwrap();
        assert_eq!(feed.skins.len(), 2);
        let skin = &feed.skins[0];
        assert_eq!(skin.title, "My Skin");
        assert_eq!(skin.creator, "Artist");
        assert_eq!(skin.downloads, 12);
        assert_eq!(skin.file_size, 1234);
        assert_eq!(skin.publication_date, "2024-01-01");
        assert_eq!(skin.post_url, "https://live.warthunder.com/post/42/en/");
        assert_eq!(
            skin.thumbnail_url.as_deref(),
            Some("https://live.warthunder.com/image.jpg")
        );
        assert!(feed.skins[1].download_url.is_none());
        assert!(!feed.has_more);
    }

    #[test]
    fn handles_unicode_titles_without_panicking() {
        assert_eq!(skin_title("スキン", ""), "スキン");
        assert_eq!(skin_title("Skin.ZIP", ""), "Skin");
    }

    #[test]
    fn reports_api_errors() {
        let error =
            parse_feed(serde_json::json!({"status": "ERR", "msg": "Unavailable"})).unwrap_err();
        assert!(error.contains("Unavailable"));
    }

    #[test]
    fn installs_a_safe_archive_without_a_wrapper() {
        let temp = tempfile::tempdir().unwrap();
        let game = game_directory(&temp);
        let archive = temp.path().join("skin.zip");
        write_archive(
            &archive,
            &[("skin.blk", b"blk"), ("texture.dds", b"texture")],
        );
        let installed = install_archive(&game, &archive, "My Skin").unwrap();
        assert_eq!(installed, game.join("UserSkins/My Skin"));
        assert_eq!(fs::read(installed.join("skin.blk")).unwrap(), b"blk");
        assert_eq!(fs::read(installed.join("texture.dds")).unwrap(), b"texture");
    }

    #[test]
    fn strips_a_single_archive_wrapper() {
        let temp = tempfile::tempdir().unwrap();
        let game = game_directory(&temp);
        let archive = temp.path().join("skin.zip");
        write_archive(
            &archive,
            &[
                ("wrapper/skin.blk", b"blk"),
                ("wrapper/textures/texture.png", b"texture"),
            ],
        );
        let installed = install_archive(&game, &archive, "Wrapped").unwrap();
        assert!(installed.join("skin.blk").is_file());
        assert!(installed.join("textures/texture.png").is_file());
    }

    #[test]
    fn rejects_traversal_and_does_not_install() {
        let temp = tempfile::tempdir().unwrap();
        let game = game_directory(&temp);
        let archive = temp.path().join("skin.zip");
        write_archive(
            &archive,
            &[("../escape.blk", b"blk"), ("texture.dds", b"texture")],
        );
        assert!(install_archive(&game, &archive, "Unsafe").is_err());
        assert!(!temp.path().join("escape.blk").exists());
        assert!(!game.join("UserSkins/Unsafe").exists());
    }

    #[test]
    fn never_overwrites_an_existing_skin_folder() {
        let temp = tempfile::tempdir().unwrap();
        let game = game_directory(&temp);
        let archive = temp.path().join("skin.zip");
        write_archive(
            &archive,
            &[("skin.blk", b"new"), ("texture.dds", b"texture")],
        );
        let first = install_archive(&game, &archive, "Duplicate").unwrap();
        fs::write(first.join("skin.blk"), b"original").unwrap();
        let second = install_archive(&game, &archive, "Duplicate").unwrap();
        assert_ne!(first, second);
        assert_eq!(fs::read(first.join("skin.blk")).unwrap(), b"original");
        assert!(second.join("skin.blk").is_file());
    }
}
