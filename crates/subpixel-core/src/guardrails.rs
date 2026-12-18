use crate::frame::Rect;
use crate::pal::WindowInfo;
use crate::ussg::find_occluding_surface;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardrailConfig {
    pub protected_app_ids: Vec<String>,
    pub protected_title_keywords: Vec<String>,
    pub max_actions_per_second: u32,
}

impl Default for GuardrailConfig {
    fn default() -> Self {
        Self {
            protected_app_ids: vec![
                "swaylock".into(),
                "pinentry".into(),
                "org.keepassxc.KeePassXC".into(),
                "1password".into(),
                "bitwarden".into(),
            ],
            protected_title_keywords: vec![
                "password".into(),
                "passphrase".into(),
                "pinentry".into(),
                "sudo ".into(),
            ],
            max_actions_per_second: 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuardrailVerdict {
    Allowed,
    KillSwitchEngaged,
    OutOfBounds { x: i32, y: i32, output: Rect },
    RateLimited,
    ProtectedSurface { surface: String },
    Occluded { blocker: String },
}

pub struct GuardrailEngine {
    pub config: GuardrailConfig,
    kill_switch: Arc<AtomicBool>,
    recent_actions: Vec<Instant>,
}

impl GuardrailEngine {
    pub fn new(config: GuardrailConfig, kill_switch: Arc<AtomicBool>) -> Self {
        Self {
            config,
            kill_switch,
            recent_actions: Vec::new(),
        }
    }

    pub fn kill_switch_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.kill_switch)
    }

    pub fn is_window_protected(&self, win: &WindowInfo) -> bool {
        if let Some(ref app_id) = win.app_id {
            let low = app_id.to_ascii_lowercase();
            if self
                .config
                .protected_app_ids
                .iter()
                .any(|p| low.contains(&p.to_ascii_lowercase()))
            {
                return true;
            }
        }
        if let Some(ref title) = win.title {
            let low = title.to_ascii_lowercase();
            if self
                .config
                .protected_title_keywords
                .iter()
                .any(|k| low.contains(&k.to_ascii_lowercase()))
            {
                return true;
            }
        }
        false
    }

    pub fn check_pointer_action(
        &mut self,
        x: i32,
        y: i32,
        output_rect: Rect,
        windows: &[WindowInfo],
        target_window_id: Option<&str>,
    ) -> GuardrailVerdict {
        if self.kill_switch.load(Ordering::Relaxed) {
            return GuardrailVerdict::KillSwitchEngaged;
        }

        if x < output_rect.x
            || y < output_rect.y
            || x >= output_rect.x + output_rect.width as i32
            || y >= output_rect.y + output_rect.height as i32
        {
            return GuardrailVerdict::OutOfBounds {
                x,
                y,
                output: output_rect,
            };
        }

        for w in windows {
            if w.focused && self.is_window_protected(w) {
                return GuardrailVerdict::ProtectedSurface {
                    surface: w
                        .app_id
                        .clone()
                        .or_else(|| w.title.clone())
                        .unwrap_or_else(|| w.id.clone()),
                };
            }
        }

        if let Some(blocker) = find_occluding_surface(x, y, windows, target_window_id) {
            return GuardrailVerdict::Occluded {
                blocker: blocker
                    .app_id
                    .clone()
                    .or_else(|| blocker.title.clone())
                    .unwrap_or_else(|| blocker.id.clone()),
            };
        }

        let now = Instant::now();
        self.recent_actions
            .retain(|t| now.duration_since(*t) < Duration::from_secs(1));
        if self.recent_actions.len() >= self.config.max_actions_per_second as usize {
            return GuardrailVerdict::RateLimited;
        }
        self.recent_actions.push(now);

        GuardrailVerdict::Allowed
    }

    pub fn check_keyboard_action(&mut self, windows: &[WindowInfo]) -> GuardrailVerdict {
        if self.kill_switch.load(Ordering::Relaxed) {
            return GuardrailVerdict::KillSwitchEngaged;
        }
        for w in windows {
            if w.focused && self.is_window_protected(w) {
                return GuardrailVerdict::ProtectedSurface {
                    surface: w
                        .app_id
                        .clone()
                        .or_else(|| w.title.clone())
                        .unwrap_or_else(|| w.id.clone()),
                };
            }
        }
        let now = Instant::now();
        self.recent_actions
            .retain(|t| now.duration_since(*t) < Duration::from_secs(1));
        if self.recent_actions.len() >= self.config.max_actions_per_second as usize {
            return GuardrailVerdict::RateLimited;
        }
        self.recent_actions.push(now);
        GuardrailVerdict::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_protected_out_of_bounds_occluded_and_kill_switch() {
        let kill = Arc::new(AtomicBool::new(false));
        let mut engine = GuardrailEngine::new(GuardrailConfig::default(), Arc::clone(&kill));
        let output = Rect::new(0, 0, 1366, 768);

        // Out of bounds
        assert!(matches!(
            engine.check_pointer_action(1500, 100, output, &[], None),
            GuardrailVerdict::OutOfBounds { .. }
        ));

        // Protected window
        let protected = vec![WindowInfo {
            id: "1".into(),
            app_id: Some("org.keepassxc.KeePassXC".into()),
            title: Some("Passwords".into()),
            rect: output,
            focused: true,
            is_overlay: false,
        }];
        assert!(matches!(
            engine.check_pointer_action(100, 100, output, &protected, None),
            GuardrailVerdict::ProtectedSurface { .. }
        ));

        // Occluded by overlay
        let overlay = vec![WindowInfo {
            id: "rofi".into(),
            app_id: Some("rofi".into()),
            title: None,
            rect: Rect::new(400, 200, 400, 300),
            focused: false,
            is_overlay: true,
        }];
        assert!(matches!(
            engine.check_pointer_action(500, 300, output, &overlay, Some("app")),
            GuardrailVerdict::Occluded { .. }
        ));

        // Kill switch
        kill.store(true, Ordering::Relaxed);
        assert_eq!(
            engine.check_pointer_action(50, 50, output, &[], None),
            GuardrailVerdict::KillSwitchEngaged
        );
    }
}
