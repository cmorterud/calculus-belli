//! The player's settings (`settings`) as the window keeps and applies them.

use std::collections::BTreeMap;

use sim_engine::input::hotkeys::{self, Keymap};
use sim_engine::render::pipeline::{Quality, Renderer};
use sim_engine::settings::{self, QualityChoice, Settings};

use super::options::Options;

pub struct Preferences {
    /// Kept between matches, and changed by the menu.
    pub settings: Settings,
    /// What was last saved, to see what changed.
    saved: Settings,
    /// Test runs neither read nor keep them, so that their pictures never depend on the machine.
    keep: bool,
    /// Which letter key does which letter's work, and the keys put into effect.
    pub keymap: Keymap,
    applied_keys: BTreeMap<String, String>,
    /// The interface size in effect: a new size waits until the mouse button is let go, so that
    /// the slider does not move under the pointer while being dragged.
    pub ui_scale: f32,
    /// The graphics settings put into effect, none at first.
    applied_quality: Option<QualityChoice>,
    applied_bloom: Option<bool>,
}

impl Preferences {
    pub fn new(keep: bool, options: &Options) -> Self {
        Self::from(if keep { settings::load() } else { Settings::default() }, keep, options)
    }

    fn from(mut settings: Settings, keep: bool, options: &Options) -> Self {
        let mut saved = settings.clone();
        // Graphics asked for on the command line, or by the page's match setup, hold over the
        // settings. The page's choices become the settings, as the page is where they are picked;
        // the command line's are for this run only.
        if let Some(quality) = options.quality {
            settings.quality = match quality {
                Quality::Low => QualityChoice::Low,
                Quality::High => QualityChoice::High,
            };
        }
        if options.bloom_given {
            settings.bloom = options.bloom;
        }
        if !cfg!(target_arch = "wasm32") {
            saved.quality = settings.quality;
            saved.bloom = settings.bloom;
        }
        let keymap = settings.keymap();
        hotkeys::show_keymap(keymap);
        Self { keymap, applied_keys: settings.keys.clone(), ui_scale: settings.ui_scale, applied_quality: None, applied_bloom: None, saved, keep, settings }
    }

    /// Settings changed in the menu or by a key: into effect, then kept. Not while a mouse
    /// button is down, so a slider being dragged neither saves on every step nor resizes the
    /// interface under the pointer.
    pub fn apply(&mut self, renderer: &mut Renderer, egui_context: &egui::Context) {
        if !egui_context.input(|input| input.pointer.any_down()) {
            if self.ui_scale != self.settings.ui_scale {
                // Panels laid out at the old size would keep its widths, and wrap.
                egui_context.memory_mut(egui::Memory::reset_areas);
            }
            self.ui_scale = self.settings.ui_scale;
            if self.settings != self.saved {
                if self.keep {
                    settings::save(&self.settings);
                }
                self.saved = self.settings.clone();
            }
        }
        if self.applied_quality != Some(self.settings.quality) {
            renderer.set_quality(self.settings.quality.quality());
            self.applied_quality = Some(self.settings.quality);
        }
        if self.applied_bloom != Some(self.settings.bloom) {
            self.set_bloom(renderer, self.settings.bloom);
        }
        egui_context.set_zoom_factor(self.ui_scale);
        if self.settings.keys != self.applied_keys {
            self.keymap = self.settings.keymap();
            hotkeys::show_keymap(self.keymap);
            self.applied_keys = self.settings.keys.clone();
        }
    }

    /// Switches bloom at once, where the graphics card has it. Whether it is on now.
    pub fn set_bloom(&mut self, renderer: &mut Renderer, wanted: bool) -> bool {
        self.settings.bloom = renderer.set_bloom(wanted);
        self.applied_bloom = Some(self.settings.bloom);
        self.settings.bloom
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn graphics_asked_for_hold_for_this_run_only() {
        let options = Options { quality: Some(Quality::Low), bloom_given: true, bloom: true, ..Options::default() };
        let preferences = Preferences::from(Settings { quality: QualityChoice::High, bloom: false, ..Settings::default() }, true, &options);
        assert!(preferences.settings.quality == QualityChoice::Low && preferences.settings.bloom);
        // Nothing to save, so that the next run is as the player set it.
        assert!(preferences.settings == preferences.saved);
    }

    #[test]
    fn nothing_asked_for_leaves_the_settings_alone() {
        let settings = Settings { quality: QualityChoice::High, ..Settings::default() };
        let preferences = Preferences::from(settings.clone(), true, &Options::default());
        assert!(preferences.settings == settings);
    }
}
