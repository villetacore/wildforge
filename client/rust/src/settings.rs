//! Player settings stored in user://settings.cfg.

use godot::classes::ConfigFile;
use godot::prelude::*;

const PATH: &str = "user://settings.cfg";

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub lang: String,
    pub sensitivity: f32,
    pub invert_y: bool,
    pub grading: bool,
    pub fullscreen: bool,
    pub server: String,
    pub username: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: if godot::classes::Os::singleton()
                .get_locale_language()
                .to_string()
                == "ru"
            {
                "ru".into()
            } else {
                "en".into()
            },
            sensitivity: 1.0,
            invert_y: false,
            grading: true,
            fullscreen: false,
            server: "ws://127.0.0.1:7777/ws".into(),
            username: String::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings::default();
        let mut cfg = ConfigFile::new_gd();
        if cfg.load(PATH) != godot::global::Error::OK {
            return s;
        }
        let get = |cfg: &Gd<ConfigFile>, key: &str, def: Variant| {
            cfg.get_value_ex("game", key).default(&def).done()
        };
        s.lang = get(&cfg, "lang", s.lang.to_variant())
            .try_to::<GString>()
            .map(|g| g.to_string())
            .unwrap_or(s.lang);
        s.sensitivity = get(&cfg, "sensitivity", s.sensitivity.to_variant())
            .try_to::<f32>()
            .unwrap_or(1.0);
        s.invert_y = get(&cfg, "invert_y", false.to_variant())
            .try_to::<bool>()
            .unwrap_or(false);
        s.grading = get(&cfg, "grading", true.to_variant())
            .try_to::<bool>()
            .unwrap_or(true);
        s.fullscreen = get(&cfg, "fullscreen", false.to_variant())
            .try_to::<bool>()
            .unwrap_or(false);
        s.server = get(&cfg, "server", s.server.to_variant())
            .try_to::<GString>()
            .map(|g| g.to_string())
            .unwrap_or(s.server);
        s.username = get(&cfg, "username", "".to_variant())
            .try_to::<GString>()
            .map(|g| g.to_string())
            .unwrap_or_default();
        s
    }

    pub fn save(&self) {
        let mut cfg = ConfigFile::new_gd();
        cfg.set_value("game", "lang", &self.lang.to_variant());
        cfg.set_value("game", "sensitivity", &self.sensitivity.to_variant());
        cfg.set_value("game", "invert_y", &self.invert_y.to_variant());
        cfg.set_value("game", "grading", &self.grading.to_variant());
        cfg.set_value("game", "fullscreen", &self.fullscreen.to_variant());
        cfg.set_value("game", "server", &self.server.to_variant());
        cfg.set_value("game", "username", &self.username.to_variant());
        let _ = cfg.save(PATH);
    }
}
