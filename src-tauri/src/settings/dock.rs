//! Everything the settings window can change. Mirrors `src/types/ipc.ts`.

use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use super::places::Places;
use crate::{
    assistants::Assistant,
    screen_time::KeepTime,
    system::Widget,
    wallpapers::Section,
    weather::{TemperatureUnit, WeatherPlace},
};

const MOST_COLORS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Whatever Windows uses for its own taskbar.
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccentSource {
    /// The colour in `accent_color`.
    Custom,
    Wallpaper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DockLayout {
    Capsules,
    Unified,
    FullWidth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IndicatorStyle {
    Adaptive,
    Dots,
    Lines,
    None,
}

/// Where the launcher searches the web, always in the user's own browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WebSearch {
    Off,
    Google,
    Bing,
    DuckDuckGo,
}

/// A page of the hub, the large panel with everything that is not on the dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HubTab {
    Controls,
    Music,
    Notes,
    ScreenTime,
    Activity,
    Wallpapers,
    Tools,
    Ai,
}

/// What the middle mouse button does to an application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MiddleClick {
    NewWindow,
    Close,
}

/// What an auto-hiding dock does when an application asks for the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OnAttention {
    /// Comes out for a few seconds.
    Briefly,
    /// Stays out until the user has looked at the application.
    UntilSeen,
    StayHidden,
}

/// What becomes of a file that is dragged from the shelf into a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DragOut {
    Copy,
    Move,
}

/// What the Dynamic Island shows by itself. Clicking it always shows everything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct IslandPreferences {
    pub enabled: bool,
    pub media: bool,
    pub volume: bool,
    pub microphone: bool,
    pub battery: bool,
    /// A program starts to use the microphone or the camera.
    pub in_use: bool,
    /// Reads what other programs tell the user. Off until the user asks for it.
    pub notifications: bool,
    /// Windows tells of it only to who listens to the keyboard. Off until the user
    /// asks for it, and never during a game.
    pub caps_lock: bool,
    pub brightness: bool,
    /// A paired device connects.
    pub bluetooth: bool,
    pub bluetooth_gone: bool,
    /// A network is joined or left.
    pub wifi: bool,
}

impl Default for IslandPreferences {
    fn default() -> Self {
        Self {
            enabled: true,
            media: true,
            volume: true,
            microphone: true,
            battery: true,
            in_use: true,
            notifications: false,
            caps_lock: false,
            brightness: true,
            bluetooth: true,
            bluetooth_gone: false,
            wifi: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DockPreferences {
    // General
    pub always_on_top: bool,
    /// Slides out of the way until the pointer reaches the bottom edge.
    pub auto_hide: bool,
    pub on_attention: OnAttention,
    pub hide_in_fullscreen: bool,
    pub alignment: Alignment,
    /// The display the dock is on; `None` means the primary one.
    pub display: Option<String>,
    /// Opens the launcher from anywhere, written like `Ctrl+Alt+Space`.
    pub launcher_shortcut: String,
    pub web_search: WebSearch,
    /// Remembers what was copied. Off until the user asks for it.
    pub clipboard: bool,
    /// Opens the clipboard history while that is on.
    pub clipboard_shortcut: String,
    /// These do nothing, and take no keys from other programs, while empty.
    pub hub_shortcut: String,
    pub switcher_shortcut: String,
    pub preview_shortcut: String,
    /// Alt+Shift+1 to 9 open the applications in the dock.
    pub app_numbers: bool,
    /// The launcher lists files that were opened lately, as Windows keeps them.
    pub recent_files: bool,
    pub shelf_drag: DragOut,
    /// Keeps the list of the shelf, encrypted, until the next start.
    pub remember_shelf: bool,
    /// The last duration chosen for the focus timer.
    pub timer_minutes: u32,

    // Appearance; sizes are in logical pixels
    pub theme: Theme,
    pub accent_source: AccentSource,
    /// Written like `#a78bfa`.
    pub accent_color: String,
    /// Percent.
    pub transparency: u32,
    pub blur: bool,
    pub dock_layout: DockLayout,
    pub app_background: bool,
    pub widget_background: bool,
    pub island_background: bool,
    pub control_background: bool,
    pub indicator_style: IndicatorStyle,
    pub icon_shadow: bool,
    pub icon_spacing: u32,
    pub corner_radius: u32,
    pub dock_size: u32,
    pub icon_size: u32,
    pub bottom_margin: u32,

    // Animations
    /// Percent of the normal speed.
    pub animation_speed: u32,
    /// How far springs overshoot, in percent.
    pub springiness: u32,
    pub magnification: bool,
    /// Percent of the normal icon size.
    pub magnification_scale: u32,
    /// Windows' own setting is respected as well.
    pub reduce_motion: bool,

    // Widgets
    /// The system widgets to show, in order.
    pub widgets: Vec<Widget>,
    pub island: IslandPreferences,
    /// Programs that run in the background.
    pub tray: bool,
    /// Windows' Recycle Bin.
    pub bin: bool,
    /// A thin button at the very end that shows the desktop.
    pub desktop_corner: bool,
    /// `widgets` always has the same order as this.
    pub places: Places,
    /// Where to show the weather for. Nothing is asked for while this is `None`.
    pub weather_place: Option<WeatherPlace>,
    pub temperature_unit: TemperatureUnit,
    /// Hidden rather than shown, so that pages of later versions appear by themselves.
    pub hidden_tabs: Vec<HubTab>,
    /// Counts how long each application is used. Off until the user asks for it.
    pub screen_time: bool,
    pub screen_time_keep: KeepTime,
    /// Asks LRCLIB for the words of what plays. Off until the user wants them.
    pub lyrics: bool,
    /// Shows the line being sung in the island, while `lyrics` is on.
    pub lyrics_on_island: bool,
    /// Tells of events ten minutes before they begin.
    pub calendar_reminders: bool,
    /// Assistants that were moved come first, in this order.
    pub assistant_order: Vec<Assistant>,
    pub hidden_assistants: Vec<Assistant>,

    /// Asks a few services for pictures. Off until the user turns it on.
    pub online_wallpapers: bool,
    /// The section a new wallpaper comes from every day, while the above is on.
    pub daily_wallpaper: Option<Section>,
    /// Colours picked from the screen, latest first, written like `#a78bfa`.
    pub recent_colors: Vec<String>,

    // Applications
    pub launcher_button: bool,
    /// Applications that are open but not pinned.
    pub running_apps: bool,
    /// One icon per application rather than one per window.
    pub group_windows: bool,
    /// Counts unread notifications on the icons, once those may be read.
    pub badges: bool,
    pub middle_click: MiddleClick,
    /// Recent files and tasks in the menu of an application.
    pub jump_lists: bool,

    // Advanced
    pub performance_mode: bool,
}

impl Default for DockPreferences {
    fn default() -> Self {
        Self {
            always_on_top: true,
            auto_hide: false,
            on_attention: OnAttention::Briefly,
            hide_in_fullscreen: true,
            alignment: Alignment::Center,
            display: None,
            launcher_shortcut: "Alt+Shift+Space".into(),
            web_search: WebSearch::Google,
            clipboard: false,
            clipboard_shortcut: "Alt+Shift+V".into(),
            hub_shortcut: String::new(),
            switcher_shortcut: String::new(),
            preview_shortcut: String::new(),
            app_numbers: false,
            recent_files: true,
            shelf_drag: DragOut::Copy,
            remember_shelf: false,
            timer_minutes: 25,
            theme: Theme::System,
            accent_source: AccentSource::Custom,
            accent_color: "#a78bfa".into(),
            transparency: 38,
            blur: true,
            dock_layout: DockLayout::Capsules,
            app_background: true,
            widget_background: true,
            island_background: true,
            control_background: true,
            indicator_style: IndicatorStyle::Adaptive,
            icon_shadow: false,
            icon_spacing: 12,
            corner_radius: 26,
            dock_size: 56,
            icon_size: 32,
            bottom_margin: 12,
            animation_speed: 100,
            springiness: 30,
            magnification: true,
            magnification_scale: 131,
            reduce_motion: false,
            widgets: Widget::DEFAULT.into(),
            island: IslandPreferences::default(),
            tray: true,
            bin: false,
            desktop_corner: false,
            places: Places::default(),
            weather_place: None,
            temperature_unit: TemperatureUnit::Region,
            hidden_tabs: Vec::new(),
            screen_time: false,
            screen_time_keep: KeepTime::TwoWeeks,
            lyrics: false,
            lyrics_on_island: false,
            calendar_reminders: true,
            assistant_order: Vec::new(),
            hidden_assistants: Vec::new(),
            online_wallpapers: false,
            daily_wallpaper: None,
            recent_colors: Vec::new(),
            launcher_button: true,
            running_apps: true,
            group_windows: true,
            badges: true,
            middle_click: MiddleClick::NewWindow,
            jump_lists: true,
            performance_mode: false,
        }
    }
}

impl DockPreferences {
    /// Applies only the named fields, so that two windows changing different
    /// settings at once cannot undo each other.
    pub fn with(&self, change: Map<String, Value>) -> serde_json::Result<Self> {
        let mut value = serde_json::to_value(self)?;
        let mut placed = change.contains_key("places");
        if let Value::Object(fields) = &mut value {
            fields.extend(change);
        }
        let new = serde_json::from_value::<Self>(value)?.tidy();
        // A widget that is shown again returns to its own place.
        placed |= new.widgets.len() != self.widgets.len()
            || new.widgets.iter().any(|w| !self.widgets.contains(w));
        Ok(new.line_up(placed))
    }

    /// Keeps the order of the widgets and their places the same. The places win
    /// when they were what changed.
    fn line_up(mut self, placed: bool) -> Self {
        if placed {
            self.places.sort(&mut self.widgets);
        } else {
            self.places.follow(&self.widgets);
        }
        self
    }

    /// Brings values from a hand-edited file into the supported range.
    fn tidy(mut self) -> Self {
        let limit = |value: &mut u32, low, high| *value = (*value).clamp(low, high);
        limit(&mut self.timer_minutes, 1, 180);
        limit(&mut self.transparency, 0, 100);
        limit(&mut self.corner_radius, 0, 36);
        limit(&mut self.icon_spacing, 4, 24);
        limit(&mut self.dock_size, 48, 72);
        limit(&mut self.icon_size, 24, 48);
        limit(&mut self.bottom_margin, 0, 48);
        limit(&mut self.animation_speed, 50, 200);
        limit(&mut self.springiness, 0, 100);
        limit(&mut self.magnification_scale, 105, 160);
        if !is_color(&self.accent_color) {
            self.accent_color = Self::default().accent_color;
        }
        let mut seen = Vec::new();
        self.widgets.retain(|widget| {
            let new = !seen.contains(widget);
            seen.push(*widget);
            new
        });
        for list in [&mut self.assistant_order, &mut self.hidden_assistants] {
            let mut seen = Vec::new();
            list.retain(|assistant| {
                let new = !seen.contains(assistant);
                seen.push(*assistant);
                new
            });
        }
        self.places.tidy();
        self.recent_colors.retain(|color| is_color(color));
        self.recent_colors.truncate(MOST_COLORS);
        self.weather_place = self.weather_place.and_then(WeatherPlace::checked);
        self
    }

    /// Taken from other programs only while there is something to open.
    pub fn active_clipboard_shortcut(&self) -> Option<&str> {
        self.clipboard.then_some(self.clipboard_shortcut.as_str())
    }

    pub fn uses_blur(&self) -> bool {
        self.blur
            && !self.performance_mode
            && (self.dock_layout != DockLayout::Capsules
                || self.app_background
                || self.widget_background
                || self.island_background
                || self.control_background)
    }

    pub fn needs_wallpaper(&self) -> bool {
        self.accent_source == AccentSource::Wallpaper
            || (self.dock_layout == DockLayout::Capsules
                && !(self.app_background
                    && self.widget_background
                    && self.island_background
                    && self.control_background))
    }
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Reads field by field, so that one value this version does not know costs
/// that setting only, not every other one and the pinned applications.
pub fn lenient<'de, D: Deserializer<'de>>(from: D) -> Result<DockPreferences, D::Error> {
    let stored = Map::<String, Value>::deserialize(from)?;
    let placed = stored.contains_key("places");
    Ok(merge(DockPreferences::default(), stored)
        .tidy()
        .line_up(placed))
}

fn merge<T: Serialize + DeserializeOwned>(defaults: T, stored: Map<String, Value>) -> T {
    let mut result = defaults;
    for (name, value) in stored {
        let Ok(Value::Object(mut fields)) = serde_json::to_value(&result) else {
            break;
        };
        fields.insert(name.clone(), value);
        match serde_json::from_value(Value::Object(fields)) {
            Ok(next) => result = next,
            Err(error) => log::warn!("Ignored the stored setting {name}: {error}"),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fields(value: Value) -> Map<String, Value> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn changes_only_what_is_named_and_within_limits() {
        let before = DockPreferences {
            timer_minutes: 40,
            ..Default::default()
        };
        let after = before
            .with(fields(json!({ "dockSize": 900, "theme": "light" })))
            .unwrap();
        assert_eq!(after.dock_size, 72);
        assert_eq!(after.theme, Theme::Light);
        assert_eq!(after.timer_minutes, 40);
        assert!(before.with(fields(json!({ "theme": "pink" }))).is_err());
    }

    #[test]
    fn one_unknown_value_does_not_cost_the_others() {
        let stored = json!({ "theme": "from the future", "autoHide": true, "removed": 1,
            "accentColor": "red", "widgets": ["clock", "cpu", "clock"], "island": { "media": false } });
        let read = lenient(stored).unwrap();
        assert_eq!(read.theme, Theme::System);
        assert!(read.auto_hide);
        assert_eq!(read.accent_color, "#a78bfa");
        assert_eq!(read.widgets, [Widget::Clock, Widget::Cpu]);
        assert!(!read.island.media && read.island.volume);
        assert!(!read.island.notifications);
        // A file from before these existed.
        assert!(read.island.brightness && read.island.bluetooth);
        assert!(!read.island.caps_lock && !read.island.bluetooth_gone && !read.island.wifi);
    }

    #[test]
    fn floating_icons_and_shared_surfaces_round_trip() {
        let floating = DockPreferences::default()
            .with(fields(json!({
                "appBackground": false, "widgetBackground": false, "islandBackground": false,
                "controlBackground": false, "indicatorStyle": "dots", "iconShadow": true,
                "cornerRadius": 0, "iconSpacing": 100
            })))
            .unwrap();
        assert!(!floating.uses_blur());
        assert_eq!((floating.corner_radius, floating.icon_spacing), (0, 24));
        assert_eq!(floating.indicator_style, IndicatorStyle::Dots);
        let stored = serde_json::to_value(&floating).unwrap();
        assert_eq!(lenient(stored).unwrap(), floating);
        let bar = floating
            .with(fields(json!({"dockLayout": "fullWidth", "iconSpacing": 0})))
            .unwrap();
        assert!(bar.uses_blur());
        assert_eq!(bar.icon_spacing, 4);
        assert!(!bar
            .with(fields(json!({"performanceMode": true})))
            .unwrap()
            .uses_blur());
        assert!(bar
            .with(fields(json!({"indicatorStyle": "other"})))
            .is_err());
    }

    #[test]
    fn old_files_keep_the_classic_look_and_unknown_styles_fall_back() {
        let dock = lenient(json!({"iconSize": 36, "dockLayout": "future"})).unwrap();
        assert_eq!(
            dock,
            DockPreferences {
                icon_size: 36,
                ..Default::default()
            }
        );
        assert!(dock.uses_blur());
    }

    #[test]
    fn widgets_and_places_agree() {
        // Files from before there were places.
        let old = lenient(json!({ "widgets": ["clock", "cpu"] })).unwrap();
        let stored = |dock: &DockPreferences| serde_json::to_value(&dock.places).unwrap();
        assert_eq!(stored(&old)["center"][0], "clock");
        assert_eq!(stored(&old)["center"][8], "cpu");

        let moved = old
            .with(fields(json!({ "places": {
                "left": ["cpu"],
                "center": ["memory", "network", "volume", "battery", "island", "launcher", "apps", "tray", "controls"],
                "right": ["clock"],
            } })))
            .unwrap();
        assert_eq!(moved.widgets, [Widget::Cpu, Widget::Clock]);
        assert_eq!(stored(&moved)["center"][0], "memory");

        // Showing one more leaves the others alone; a new order does not.
        let shown = moved
            .with(fields(json!({ "widgets": ["volume", "cpu", "clock"] })))
            .unwrap();
        assert_eq!(shown.places, moved.places);
        assert_eq!(shown.widgets, [Widget::Cpu, Widget::Volume, Widget::Clock]);
        let swapped = shown
            .with(fields(json!({ "widgets": ["clock", "volume", "cpu"] })))
            .unwrap();
        assert_eq!(stored(&swapped)["left"][0], "clock");
        assert_eq!(stored(&swapped)["right"][0], "cpu");
        assert_eq!(
            lenient(serde_json::to_value(&swapped).unwrap()).unwrap(),
            swapped
        );
    }

    /// As written by the version before the weather, with parts at the edges.
    #[test]
    fn files_from_before_the_weather_keep_their_arrangement() {
        let stored = json!({
            "widgets": ["volume", "cpu", "clock"],
            "places": {
                "left": ["volume"],
                "center": ["cpu", "memory", "network", "battery", "island", "launcher", "apps", "tray"],
                "right": ["clock", "controls"],
            },
        });
        let read = lenient(stored).unwrap();
        assert_eq!(read.widgets, [Widget::Volume, Widget::Cpu, Widget::Clock]);
        assert_eq!(
            serde_json::to_value(&read.places).unwrap(),
            json!({
                "left": ["volume", "microphone"],
                "center": ["cpu", "memory", "network", "speed", "battery", "language", "island",
                    "launcher", "apps", "tray", "bin"],
                "right": ["clock", "weather", "controls"],
            })
        );
        assert_eq!(read.weather_place, None);

        // Turning it on leaves the others where they were.
        let on = read
            .with(fields(
                json!({ "widgets": ["volume", "cpu", "clock", "weather"] }),
            ))
            .unwrap();
        assert_eq!(on.places, read.places);
        assert_eq!(on.widgets.last(), Some(&Widget::Weather));
    }

    #[test]
    fn the_weather_is_off_and_nowhere_until_chosen() {
        let fresh = DockPreferences::default();
        assert!(!fresh.widgets.contains(&Widget::Weather));
        assert_eq!(fresh.weather_place, None);
        let place = |latitude: Value| {
            json!({ "weatherPlace": { "name": "London", "area": "England",
                "latitude": latitude, "longitude": -0.12574 } })
        };
        let chosen = fresh.with(fields(place(json!(51.50853)))).unwrap();
        let london = chosen.weather_place.as_ref().unwrap();
        assert_eq!((london.latitude, london.longitude), (51.51, -0.13));
        let stored = serde_json::to_value(&chosen).unwrap();
        assert_eq!(lenient(stored).unwrap(), chosen);

        // One bad value costs only itself.
        let mut stored = place(json!(910));
        stored["temperatureUnit"] = json!("fahrenheit");
        let read = lenient(stored).unwrap();
        assert_eq!(read.weather_place, None);
        assert_eq!(read.temperature_unit, TemperatureUnit::Fahrenheit);
        let gone = chosen
            .with(fields(json!({ "weatherPlace": null })))
            .unwrap();
        assert_eq!(gone.weather_place, None);
    }

    #[test]
    fn screen_time_is_off_and_short_until_asked_for() {
        let read = |value| lenient(value).unwrap();
        for old in [json!({}), json!({ "screenTimeKeep": "forever" })] {
            let preferences = read(old);
            assert!(!preferences.screen_time);
            assert_eq!(preferences.screen_time_keep, KeepTime::TwoWeeks);
        }
        let chosen = read(json!({ "screenTime": true, "screenTimeKeep": "twoYears" }));
        assert!(chosen.screen_time);
        assert_eq!(chosen.screen_time_keep, KeepTime::TwoYears);
    }

    #[test]
    fn assistants_are_listed_once_and_lyrics_stay_off() {
        let stored =
            json!({ "assistantOrder": ["grok", "claude", "grok"], "lyricsOnIsland": true });
        let read = lenient(stored).unwrap();
        assert_eq!(read.assistant_order, [Assistant::Grok, Assistant::Claude]);
        assert!(read.lyrics_on_island && !read.lyrics);
        // One this version does not know costs the order, and nothing else.
        let read = lenient(json!({ "assistantOrder": ["new"], "lyrics": true })).unwrap();
        assert!(read.assistant_order.is_empty() && read.lyrics);
    }

    #[test]
    fn no_wallpaper_comes_from_the_internet_until_asked_for() {
        let fresh = DockPreferences::default();
        assert!(!fresh.online_wallpapers && fresh.daily_wallpaper.is_none());
        let read = lenient(json!({ "onlineWallpapers": true, "dailyWallpaper": "gone",
            "recentColors": ["#aabbcc", "red", "#AABBCC"] }))
        .unwrap();
        assert!(read.online_wallpapers && read.daily_wallpaper.is_none());
        assert_eq!(read.recent_colors, ["#aabbcc", "#AABBCC"]);
    }

    #[test]
    fn defaults_are_within_their_own_limits() {
        let defaults = DockPreferences::default();
        assert_eq!(defaults.clone().tidy(), defaults);
    }
}
