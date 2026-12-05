// Screenshots for the README: with CREWS_SHOOT=<folder>, the demo build walks through the scenes
// below in the Crews Dark theme, saves what the window shows as <folder>/<scene>.png
// and quits. A scene is a list of the same messages clicks and shortcuts send, so the shots
// show the real app, never a mock-up. scripts/shoot-readme.sh runs this and frames the results.

use crate::Message;
use crate::demo::fixtures::{FIXTURES, Fixtures};
use crate::shortcuts::Shortcut;
use crate::style::ThemeName;
use iced::{Size, Task, window};
use std::path::PathBuf;
use std::time::Duration;

// Time for the first data, avatars and fonts to arrive before the first shot
const WARM_UP: Duration = Duration::from_secs(4);
// Time for a scene's pictures and layout to settle
const SETTLE: Duration = Duration::from_millis(1500);
// A little taller than the default window, so the chat in the shots starts at a message
const WINDOW: Size = Size::new(1240.0, 830.0);

#[derive(Debug, Clone)]
pub enum Event {
    Scene(usize),
    Captured(usize, window::Screenshot),
}

struct Scene {
    name: String,
    // Sent in order to set the scene up, then the ones in `close` take it down again
    open: Vec<Message>,
    close: Vec<Message>,
}

// The theme the features are shown in
const THEME: ThemeName = ThemeName::CrewsDark;
const ALL_THEMES: [ThemeName; 8] = [
    ThemeName::CrewsDark,
    ThemeName::Graphite,
    ThemeName::Midnight,
    ThemeName::Nord,
    ThemeName::Ember,
    ThemeName::HighContrast,
    ThemeName::Paper,
    ThemeName::Sand,
];

fn scenes(fixtures: &Fixtures) -> Vec<Scene> {
    let release = fixtures.chat_id("release");
    let (platform, releases) = fixtures.channel_ids("platform", "releases");
    let features: Vec<(&str, Vec<Message>, Vec<Message>)> = vec![
        ("chat", vec![Message::OpenChat(release.clone())], vec![]),
        (
            "quick-switcher",
            vec![
                Message::OpenChat(release.clone()),
                Message::Shortcut(Shortcut::QuickSwitcher),
                Message::QuickSwitcherQueryChanged("re".to_string()),
            ],
            vec![Message::Shortcut(Shortcut::QuickSwitcher)],
        ),
        // As a click on the channel does: load it, then show it
        (
            "channel",
            vec![Message::PrefetchTeam(platform.clone(), releases.clone()), Message::OpenTeam(platform, releases)],
            vec![],
        ),
        ("activity", vec![Message::Shortcut(Shortcut::Activity)], vec![]),
        (
            "settings",
            vec![Message::OpenChat(release.clone()), Message::ToggleSettings],
            vec![Message::ToggleSettings],
        ),
        (
            "shortcuts",
            vec![Message::OpenChat(release.clone()), Message::Shortcut(Shortcut::ShortcutsHelp)],
            vec![Message::Shortcut(Shortcut::ShortcutsHelp)],
        ),
    ];

    let mut scenes = Vec::new();
    for (name, open, close) in features {
        let mut steps = vec![Message::PickTheme(THEME)];
        steps.extend(open);
        scenes.push(Scene { name: name.to_string(), open: steps, close });
    }
    // The same chat in every theme, for the themes mosaic
    for theme in ALL_THEMES {
        scenes.push(Scene {
            name: format!("theme-{}", theme.label().to_lowercase().replace(' ', "-")),
            open: vec![Message::PickTheme(theme), Message::OpenChat(release.clone())],
            close: vec![],
        });
    }
    scenes
}

fn out_dir() -> Option<PathBuf> {
    std::env::var_os("CREWS_SHOOT").map(PathBuf::from)
}

// Starts the scenes when CREWS_SHOOT is set
pub fn start() -> Task<Message> {
    if out_dir().is_none() {
        return Task::none();
    }
    window::latest()
        .and_then(|id| window::resize(id, WINDOW))
        .chain(later(WARM_UP, Event::Scene(0)))
}

pub fn update(event: Event) -> Task<Message> {
    let scenes = scenes(&FIXTURES);
    match event {
        Event::Scene(index) => {
            let Some(scene) = scenes.get(index) else {
                return iced::exit();
            };
            sequence(scene.open.clone()).chain(
                Task::future(tokio::time::sleep(SETTLE)).discard(),
            ).chain(
                window::latest()
                    .and_then(window::screenshot)
                    .map(move |shot| Message::Demo(Event::Captured(index, shot))),
            )
        }
        Event::Captured(index, shot) => {
            let scene = &scenes[index];
            if let Err(e) = save(&scene.name, &shot) {
                eprintln!("Couldn't save the {} screenshot: {e}", scene.name);
            }
            sequence(scene.close.clone()).chain(Task::done(Message::Demo(Event::Scene(index + 1))))
        }
    }
}

fn sequence(messages: Vec<Message>) -> Task<Message> {
    messages.into_iter().fold(Task::none(), |task, message| task.chain(Task::done(message)))
}

fn later(delay: Duration, event: Event) -> Task<Message> {
    Task::future(async move {
        tokio::time::sleep(delay).await;
        Message::Demo(event)
    })
}

fn save(name: &str, shot: &window::Screenshot) -> Result<(), Box<dyn std::error::Error>> {
    let dir = out_dir().ok_or("CREWS_SHOOT isn't set")?;
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{name}.png"));
    image::save_buffer(&path, &shot.rgba, shot.size.width, shot.size.height, image::ColorType::Rgba8)?;
    println!("Saved {}", path.display());
    Ok(())
}
