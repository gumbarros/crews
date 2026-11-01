use crate::Message;
use crate::widgets::{gif::Gif, viewport::ViewportHandler};
use bytes::Bytes;
use iced::widget::{container, image, space};
use iced::{Color, ContentFit, Element};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::str::FromStr;
use crate::utils::{project_dirs, write_atomic};
use std::fs::create_dir_all;

// Extensions a still image can be cached under besides "jpeg". iced picks the decoder from the
// file extension, so a PNG saved as .jpeg fails to decode and renders as nothing. A GIF shows as
// its first frame.
const STILL_IMAGE_EXTENSIONS: [&str; 3] = ["png", "webp", "gif"];

fn image_cache_dir() -> PathBuf {
    let project_dirs = project_dirs();
    let mut cache_dir = project_dirs.unwrap().cache_dir().to_path_buf();
    cache_dir.push("image-cache");
    cache_dir
}

// The cache name of an inline message image. Its url is the most consistent id it has.
pub fn ams_image_identifier(url: &str) -> String {
    url.replace("https:", "")
        .replace("/", "")
        .replace(":", "") // Windows
}

// Removes the copies sent images were shown from until Teams echoed them back
pub fn remove_local_previews() {
    let prefix = ams_image_identifier(crate::attachments::LOCAL_PREVIEW_PREFIX);
    let Ok(entries) = std::fs::read_dir(image_cache_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

// Path of a cached still image: whichever real format it was saved as, else the .jpeg path
pub fn cached_image_path(identifier: &str) -> PathBuf {
    let cache_dir = image_cache_dir();
    STILL_IMAGE_EXTENSIONS
        .iter()
        .map(|extension| cache_dir.join(format!("{}.{}", identifier, extension)))
        .find(|path| path.exists())
        .unwrap_or_else(|| cache_dir.join(format!("{}.jpeg", identifier)))
}

pub fn save_cached_image(identifier: String, extension: &str, bytes: Bytes) {
    let mut cache_dir = image_cache_dir();

    if !cache_dir.exists() {
        create_dir_all(&cache_dir).expect("Failed to create image-cache directory");
    }

    // Still images come back as JPEG, PNG, WebP or GIF; save them under their real extension
    let saved_as = match (extension, ::image::guess_format(&bytes)) {
        ("jpeg", Ok(::image::ImageFormat::Png)) => "png",
        ("jpeg", Ok(::image::ImageFormat::WebP)) => "webp",
        ("jpeg", Ok(::image::ImageFormat::Gif)) => "gif",
        _ => extension,
    };

    if saved_as != extension {
        // Drop a copy that an older build saved under the wrong extension
        let _ = std::fs::remove_file(cache_dir.join(format!("{}.jpeg", identifier)));
    }

    cache_dir.push(format!("{}.{}", identifier, saved_as));
    if !cache_dir.exists() {
        let _ = write_atomic(&cache_dir, &bytes);
    }
}

pub fn c_cached_image<'a>(
    identifier: String,
    on_enter_unique: Message,
    image_width: f32,
    image_height: f32,
    border_radius: f32,
) -> Element<'a, Message> {
    // Once cached the picture isn't fetched again: saving never replaces a cached copy, so another
    // download would be thrown away
    let image_path = cached_image_path(&identifier);
    if image_path.exists() {
        return container(
            image(image_path)
                .content_fit(ContentFit::Fill)
                .width(image_width)
                .height(image_height)
                .border_radius(border_radius),
        )
        .into();
    }

    c_placeholder(identifier, on_enter_unique, image_width, image_height)
}

// Grey box that fetches its picture the first time it is on screen. The trigger fills it: an
// empty one is never in the viewport, so it never fetches.
fn c_placeholder<'a>(
    identifier: String,
    on_enter_unique: Message,
    image_width: f32,
    image_height: f32,
) -> Element<'a, Message> {
    let trigger = space().width(iced::Length::Fill).height(iced::Length::Fill);
    container(ViewportHandler::new(trigger).on_enter_unique(identifier, on_enter_unique))
        .style(|_| container::Style {
            background: Some(
                Color::from_str("#b8b4b4")
                    .expect("Background color is invalid.")
                    .into(),
            ),

            ..Default::default()
        })
        .width(image_width)
        .height(image_height)
        .into()
}

// Image urls whose download failed (e.g. an expired signed link), so the view can show
// something else instead of an empty placeholder
static FAILED_DOWNLOADS: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

pub fn mark_download_failed(url: &str) {
    FAILED_DOWNLOADS.lock().unwrap().insert(url.to_string());
}

pub fn download_failed(url: &str) -> bool {
    FAILED_DOWNLOADS.lock().unwrap().contains(url)
}

// Seconds to wait before each new try of a picture whose download failed for a reason that may
// pass. Three tries at most, so a picture that keeps failing costs Teams four requests a session.
const RETRY_DELAYS: [u64; 3] = [30, 120, 600];

static FAILED_ATTEMPTS: LazyLock<Mutex<HashMap<String, usize>>> = LazyLock::new(Default::default);

// Counts a failed download of `url` and says how long to wait before trying it again, or None
// once it has had all its tries
pub fn next_retry(url: &str, retry_after: Option<u64>) -> Option<Duration> {
    let mut attempts = FAILED_ATTEMPTS.lock().unwrap();
    let attempt = attempts.entry(url.to_string()).or_default();
    let delay = retry_delay(*attempt, retry_after);
    *attempt += 1;
    delay
}

// The wait before try `attempt` + 1: the planned one, or longer when Teams asks for it
fn retry_delay(attempt: usize, retry_after: Option<u64>) -> Option<Duration> {
    RETRY_DELAYS
        .get(attempt)
        .map(|delay| Duration::from_secs((*delay).max(retry_after.unwrap_or(0))))
}

// Like c_cached_image, for an image whose url changes while the picture doesn't (card avatars
// come with a fresh signed token on every card). It's cached under the stable `identifier`, and
// each distinct url (`fetch_key`) is tried once until one of them succeeds. Once cached it isn't
// fetched again, since the old links on older cards have expired anyway.
pub fn c_cached_image_keyed<'a>(
    identifier: &str,
    fetch_key: String,
    on_enter_unique: Message,
    image_width: f32,
    image_height: f32,
    border_radius: f32,
) -> Element<'a, Message> {
    let image_path = cached_image_path(identifier);
    if image_path.exists() {
        return image(image_path)
            .content_fit(ContentFit::Fill)
            .width(image_width)
            .height(image_height)
            .border_radius(border_radius)
            .into();
    }

    // The trigger fills the placeholder: an empty one is never in the viewport, so it never fetches
    let trigger = space().width(iced::Length::Fill).height(iced::Length::Fill);
    container(ViewportHandler::new(trigger).on_enter_unique(fetch_key, on_enter_unique))
        .style(move |_| container::Style {
            background: Some(
                Color::from_str("#b8b4b4")
                    .expect("Background color is invalid.")
                    .into(),
            ),
            border: iced::border::rounded(border_radius),
            ..Default::default()
        })
        .width(image_width)
        .height(image_height)
        .into()
}

pub fn c_cached_gif<'a>(
    identifier: String,
    on_enter_unique: Message,
    image_width: f32,
    image_height: f32,
) -> Element<'a, Message> {
    let project_dirs = project_dirs();

    let mut image_path = project_dirs.unwrap().cache_dir().to_path_buf();
    image_path.push("image-cache");
    image_path.push(format!("{}.gif", identifier));
    if image_path.exists() {
        return container(
            Gif::new(image_path)
                .content_fit(ContentFit::Fill)
                .width(image_width.into())
                .height(image_height.into()),
        )
        .into();
    }

    c_placeholder(identifier, on_enter_unique, image_width, image_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failing_picture_is_tried_three_more_times_further_apart() {
        let delays: Vec<_> = (0..5).map(|attempt| retry_delay(attempt, None)).collect();
        assert_eq!(
            delays,
            vec![
                Some(Duration::from_secs(30)),
                Some(Duration::from_secs(120)),
                Some(Duration::from_secs(600)),
                None,
                None
            ]
        );
    }

    #[test]
    fn throttling_waits_at_least_as_long_as_teams_asks() {
        assert_eq!(retry_delay(0, Some(90)), Some(Duration::from_secs(90)));
        assert_eq!(retry_delay(2, Some(90)), Some(Duration::from_secs(600)));
        assert_eq!(retry_delay(3, Some(90)), None);
    }

    #[test]
    fn each_picture_counts_its_own_tries() {
        let url = "https://ch-prod.asyncgw.teams.microsoft.com/v1/objects/test-retry/views/imgo";
        let other = "https://ch-prod.asyncgw.teams.microsoft.com/v1/objects/test-retry-other/views/imgo";
        assert_eq!(next_retry(url, None), Some(Duration::from_secs(30)));
        assert_eq!(next_retry(url, None), Some(Duration::from_secs(120)));
        assert_eq!(next_retry(other, None), Some(Duration::from_secs(30)));
        assert_eq!(next_retry(url, None), Some(Duration::from_secs(600)));
        assert_eq!(next_retry(url, None), None);
    }
}
