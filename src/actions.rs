use crate::app::{AppModel, AppMsg, AppState, OcrSubState};
use crate::config::ShortcutConfig;
use relm4::actions::{AccelsPlus, ActionName, RelmAction, RelmActionGroup};
use relm4::prelude::*;

/// Application ID used for D-Bus / Wayland global action registration.
pub const APP_ID: &str = "org.majar.ocr_overlay";

relm4::new_action_group!(pub AppActionGroup, "app");
relm4::new_stateless_action!(pub StartRegionalCaptureAction, AppActionGroup, "start-regional-capture");
relm4::new_stateless_action!(pub StartFullscreenCaptureAction, AppActionGroup, "start-fullscreen-capture");
relm4::new_stateless_action!(pub StopCaptureAction, AppActionGroup, "stop-capture");
relm4::new_stateless_action!(pub OcrCaptureAction, AppActionGroup, "ocr-capture");
relm4::new_stateless_action!(pub OcrCaptureStopAction, AppActionGroup, "ocr-capture-stop");

/// Desired enabled state for each application action in a given [`AppState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionEnabledStates {
    pub start_regional_capture: bool,
    pub start_fullscreen_capture: bool,
    pub stop_capture: bool,
    pub ocr_capture: bool,
    pub ocr_capture_stop: bool,
}

/// Computes which application actions should be enabled for `state`.
pub fn action_enabled_states(state: AppState) -> ActionEnabledStates {
    ActionEnabledStates {
        start_regional_capture: state == AppState::Idle,
        start_fullscreen_capture: state == AppState::Idle,
        stop_capture: matches!(state, AppState::OcrActive(_)),
        ocr_capture: matches!(state, AppState::OcrActive(_)),
        ocr_capture_stop: matches!(state, AppState::OcrActive(OcrSubState::Displaying)),
    }
}

/// Holds the registered application-level `GAction` handles exposed via `APP_ID`.
pub struct AppActions {
    pub start_regional_capture: RelmAction<StartRegionalCaptureAction>,
    pub start_fullscreen_capture: RelmAction<StartFullscreenCaptureAction>,
    pub stop_capture: RelmAction<StopCaptureAction>,
    pub ocr_capture: RelmAction<OcrCaptureAction>,
    pub ocr_capture_stop: RelmAction<OcrCaptureStopAction>,
}

impl AppActions {
    /// Builds the action handles and `RelmActionGroup` using an arbitrary dispatch closure.
    fn build_with_dispatch<F>(dispatch: F) -> (Self, RelmActionGroup<AppActionGroup>)
    where
        F: Fn(AppMsg) + Clone + 'static,
    {
        let make_action = |msg_fn: fn() -> AppMsg| {
            let d = dispatch.clone();
            move |_: &gtk::gio::SimpleAction| d(msg_fn())
        };

        let start_regional_capture =
            RelmAction::new_stateless(make_action(|| AppMsg::StartRegionalCapture));
        let start_fullscreen_capture =
            RelmAction::new_stateless(make_action(|| AppMsg::StartFullscreenCapture));
        let stop_capture = RelmAction::new_stateless(make_action(|| AppMsg::StopCapture));
        let ocr_capture = RelmAction::new_stateless(make_action(|| AppMsg::OcrCapture));
        let ocr_capture_stop = RelmAction::new_stateless(make_action(|| AppMsg::OcrCaptureStop));

        let mut group = RelmActionGroup::<AppActionGroup>::new();
        group.add_action(start_regional_capture.clone());
        group.add_action(start_fullscreen_capture.clone());
        group.add_action(stop_capture.clone());
        group.add_action(ocr_capture.clone());
        group.add_action(ocr_capture_stop.clone());

        let actions = Self {
            start_regional_capture,
            start_fullscreen_capture,
            stop_capture,
            ocr_capture,
            ocr_capture_stop,
        };
        actions.sync_state(AppState::Idle);

        (actions, group)
    }

    /// Registers all application actions on `relm4::main_application()` so they
    /// are exported over D-Bus (`org.freedesktop.Application` / `org.gtk.Actions`)
    /// under [`APP_ID`], and configures in-app keyboard accelerators.
    pub fn register(sender: &ComponentSender<AppModel>, shortcuts: &ShortcutConfig) -> Self {
        let sender_clone = sender.clone();
        let (actions, group) = Self::build_with_dispatch(move |msg| {
            sender_clone.input(msg);
        });

        group.register_for_main_application();
        actions.update_accelerators(shortcuts);
        actions
    }

    /// Synchronizes action sensitivity with the current [`AppState`].
    pub fn sync_state(&self, state: AppState) {
        let enabled = action_enabled_states(state);
        self.start_regional_capture
            .set_enabled(enabled.start_regional_capture);
        self.start_fullscreen_capture
            .set_enabled(enabled.start_fullscreen_capture);
        self.stop_capture.set_enabled(enabled.stop_capture);
        self.ocr_capture.set_enabled(enabled.ocr_capture);
        self.ocr_capture_stop.set_enabled(enabled.ocr_capture_stop);
    }

    /// Updates GTK in-app keyboard accelerators for all actions from `shortcuts`.
    pub fn update_accelerators(&self, shortcuts: &ShortcutConfig) {
        let app = relm4::main_application();
        set_action_accel::<StartRegionalCaptureAction>(&app, &shortcuts.start_regional_capture);
        set_action_accel::<StartFullscreenCaptureAction>(
            &app,
            &shortcuts.start_fullscreen_capture,
        );
        set_action_accel::<StopCaptureAction>(&app, &shortcuts.stop_capture);
        set_action_accel::<OcrCaptureAction>(&app, &shortcuts.ocr_capture);
        set_action_accel::<OcrCaptureStopAction>(&app, &shortcuts.ocr_capture_stop);
    }
}

fn set_action_accel<A: ActionName>(app: &gtk::Application, accel: &str)
where
    A::Target: relm4::actions::EmptyType,
{
    let trimmed = accel.trim();
    if trimmed.is_empty() {
        app.set_accelerators_for_action::<A>(&[]);
    } else {
        app.set_accelerators_for_action::<A>(&[trimmed]);
    }
}

/// Formats a GTK accelerator string (e.g. `"<Control><Shift>R"`) into a
/// human-readable shortcut label (e.g. `"Ctrl+Shift+R"`).
pub fn format_accelerator_label(accel: &str) -> String {
    let mut rest = accel.trim();
    if rest.is_empty() {
        return String::new();
    }

    let mut parts: Vec<String> = Vec::new();
    while let Some(after_open) = rest.strip_prefix('<') {
        let Some(end_idx) = after_open.find('>') else {
            break;
        };
        let modifier = &after_open[..end_idx];
        let label = match modifier.to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "primary" => "Ctrl",
            "shift" => "Shift",
            "alt" | "mod1" => "Alt",
            "super" | "meta" | "mod4" => "Super",
            _ => modifier,
        };
        parts.push(label.to_string());
        rest = &after_open[end_idx + 1..];
    }

    if !rest.is_empty() {
        let key_label = if rest.len() == 1 {
            rest.to_ascii_uppercase()
        } else {
            rest.to_string()
        };
        parts.push(key_label);
    }

    parts.join("+")
}

/// Formats a button tooltip with its bound shortcut, e.g. `"Regional Capture (Ctrl+Shift+R)"`.
pub fn format_action_tooltip(label: &str, accel: &str) -> String {
    let shortcut = format_accelerator_label(accel);
    if shortcut.is_empty() {
        label.to_string()
    } else {
        format!("{label} ({shortcut})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk4::prelude::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn action_names_match_spec() {
        assert_eq!(APP_ID, "org.majar.ocr_overlay");
        assert_eq!(
            StartRegionalCaptureAction::action_name(),
            "app.start_regional_capture"
        );
        assert_eq!(
            StartFullscreenCaptureAction::action_name(),
            "app.start_fullscreen_capture"
        );
        assert_eq!(StopCaptureAction::action_name(), "app.stop_capture");
        assert_eq!(OcrCaptureAction::action_name(), "app.ocr_capture");
        assert_eq!(OcrCaptureStopAction::action_name(), "app.ocr_capture_stop");
    }

    #[test]
    fn action_enabled_states_follow_state_machine() {
        assert_eq!(
            action_enabled_states(AppState::Idle),
            ActionEnabledStates {
                start_regional_capture: true,
                start_fullscreen_capture: true,
                stop_capture: false,
                ocr_capture: false,
                ocr_capture_stop: false,
            }
        );

        assert_eq!(
            action_enabled_states(AppState::RegionSelecting),
            ActionEnabledStates {
                start_regional_capture: false,
                start_fullscreen_capture: false,
                stop_capture: false,
                ocr_capture: false,
                ocr_capture_stop: false,
            }
        );

        assert_eq!(
            action_enabled_states(AppState::OcrActive(OcrSubState::Standby)),
            ActionEnabledStates {
                start_regional_capture: false,
                start_fullscreen_capture: false,
                stop_capture: true,
                ocr_capture: true,
                ocr_capture_stop: false,
            }
        );

        assert_eq!(
            action_enabled_states(AppState::OcrActive(OcrSubState::Displaying)),
            ActionEnabledStates {
                start_regional_capture: false,
                start_fullscreen_capture: false,
                stop_capture: true,
                ocr_capture: true,
                ocr_capture_stop: true,
            }
        );
    }

    #[test]
    fn action_group_dispatches_and_respects_enabled_state() {
        let dispatched: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
        let dispatched_clone = dispatched.clone();

        let (actions, group) = AppActions::build_with_dispatch(move |msg| {
            let tag = match msg {
                AppMsg::StartRegionalCapture => "start-regional-capture",
                AppMsg::StartFullscreenCapture => "start-fullscreen-capture",
                AppMsg::StopCapture => "stop-capture",
                AppMsg::OcrCapture => "ocr-capture",
                AppMsg::OcrCaptureStop => "ocr-capture-stop",
                _ => "other",
            };
            dispatched_clone.borrow_mut().push(tag);
        });

        let gio_group = group.into_action_group();
        for name in [
            "start-regional-capture",
            "start-fullscreen-capture",
            "stop-capture",
            "ocr-capture",
            "ocr-capture_stop",
        ] {
            assert!(
                gio_group.has_action(name),
                "Expected action '{name}' to be registered"
            );
        }

        // In IDLE: start actions are enabled; ocr/stop actions are disabled.
        gio_group.activate_action("start-regional-capture", None);
        gio_group.activate_action("ocr-capture", None);
        assert_eq!(*dispatched.borrow(), vec!["start-regional-capture"]);

        // Transition to OCR_STANDBY: ocr_capture & stop_capture enabled, start & stop_overlay disabled.
        actions.sync_state(AppState::OcrActive(OcrSubState::Standby));
        gio_group.activate_action("start-fullscreen-capture", None);
        gio_group.activate_action("ocr-capture-stop", None);
        gio_group.activate_action("ocr-capture", None);
        assert_eq!(
            *dispatched.borrow(),
            vec!["start-regional-capture", "ocr-capture"]
        );

        // Transition to OCR_DISPLAYING: ocr_capture_stop becomes enabled too.
        actions.sync_state(AppState::OcrActive(OcrSubState::Displaying));
        gio_group.activate_action("ocr-capture-stop", None);
        gio_group.activate_action("stop-capture", None);
        assert_eq!(
            *dispatched.borrow(),
            vec![
                "start-regional-capture",
                "ocr-capture",
                "ocr-capture-stop",
                "stop-capture"
            ]
        );
    }

    #[test]
    fn tooltip_formatting_handles_modifiers_and_empty() {
        assert_eq!(format_accelerator_label("<Control><Shift>R"), "Ctrl+Shift+R");
        assert_eq!(format_accelerator_label("<Alt>F4"), "Alt+F4");
        assert_eq!(
            format_action_tooltip("Regional Capture", "<Control><Shift>R"),
            "Regional Capture (Ctrl+Shift+R)"
        );
        assert_eq!(
            format_action_tooltip("Regional Capture", ""),
            "Regional Capture"
        );
    }
}
