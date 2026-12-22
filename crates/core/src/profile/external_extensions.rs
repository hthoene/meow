//! Extensions that other programs on the computer added. None of them runs until the user agreed.

use meow_ui_protocol::{
    ExtensionAction, ExtensionId, ExtensionSettings, ExternalExtension, UiEvent,
};

use super::Profile;
use crate::{Extension, ExtensionSource, WindowId, engine::Engine};

/// What the engine was asked to do about extensions.
#[derive(Default)]
pub(super) struct ExtensionChanges {
    /// Extensions that are being switched on or off.
    running: Vec<(ExtensionId, bool)>,
    failed: Vec<ExtensionId>,
}

impl<E: Engine> Profile<E> {
    pub(super) fn change_extensions(&mut self, extensions: Vec<Extension>) {
        self.extensions = extensions;
        for (id, is_enabled) in self.extensions.iter().map(status) {
            let running = &mut self.extension_changes.running;
            running.retain(|change| *change != (id.clone(), is_enabled));
        }
        self.switch_off_unwanted();
        self.emit_to_all(&UiEvent::ExtensionsChanged {
            extensions: self.extension_actions(),
        });
        self.report_external_extensions();
    }

    /// Chromium itself keeps new extensions from other programs off on Windows and macOS only.
    fn switch_off_unwanted(&mut self) {
        let is_unwanted = |extension: &&Extension| {
            let changes = &self.extension_changes.running;
            extension.status.is_enabled
                && !self.is_wanted(extension)
                && changes.iter().all(|(id, _)| *id != extension.id)
        };
        let unwanted = self.extensions.iter().filter(is_unwanted);
        let unwanted: Vec<_> = unwanted.map(|extension| extension.id.clone()).collect();
        for id in unwanted {
            // Something else than Meow switched it on, so an earlier answer is no longer valid.
            if self.decision(&id).is_some() {
                self.data.settings.update(|settings| {
                    settings.extension_decisions.remove(&id.0);
                });
            }
            self.switch(id, false);
        }
    }

    pub(super) fn report_failed_extension(&mut self, id: ExtensionId) {
        let changes = &mut self.extension_changes;
        changes.running.retain(|(running, _)| *running != id);
        if !changes.failed.contains(&id) {
            changes.failed.push(id);
        }
        self.report_external_extensions();
    }

    pub(super) fn set_extension_enabled(&mut self, id: ExtensionId, enabled: bool) {
        let Some(is_enabled) = self.decide(&id, enabled) else {
            return;
        };
        if is_enabled != enabled {
            self.switch(id, enabled);
        }
        self.report_external_extensions();
    }

    pub(super) fn remove_extension(&mut self, window: WindowId, id: &ExtensionId) {
        if self.decide(id, false).is_some() {
            self.engine().remove_extension(window, id);
            self.report_external_extensions();
        }
    }

    pub(super) fn set_extension_settings(&mut self, settings: ExtensionSettings) {
        self.emit_to_all(&UiEvent::ExtensionSettingsChanged {
            settings: settings.clone(),
        });
        self.data.settings.update(|all| all.extensions = settings);
        self.report_external_extensions();
    }

    /// The icons in the toolbar.
    pub(super) fn extension_actions(&self) -> Vec<ExtensionAction> {
        self.extensions
            .iter()
            .filter(|extension| extension.status.is_enabled && self.is_wanted(extension))
            .filter_map(Extension::to_action)
            .collect()
    }

    pub(crate) fn external_extensions(&self) -> Vec<ExternalExtension> {
        let asks = self.data.settings.get().extensions.ask_about_external;
        let describe = |extension: &Extension| {
            let ExtensionSource::Program { is_confirmed } = extension.status.source else {
                return None;
            };
            Some(ExternalExtension {
                id: extension.id.clone(),
                name: extension.name.clone(),
                icon: extension.icon.clone(),
                access: extension.access.clone(),
                enabled: extension.status.is_enabled && self.is_wanted(extension),
                is_question: asks && !is_confirmed && self.decision(&extension.id).is_none(),
                has_failed: self.extension_changes.failed.contains(&extension.id),
            })
        };
        self.extensions.iter().filter_map(describe).collect()
    }

    fn switch(&mut self, id: ExtensionId, enabled: bool) {
        self.engine().set_extension_enabled(self.id(), &id, enabled);
        let running = &mut self.extension_changes.running;
        running.retain(|(running, _)| *running != id);
        running.push((id, enabled));
    }

    /// Remembers what the user decided about an extension from another program. Returns whether it
    /// is switched on once the engine is done, or none if there is no such extension.
    fn decide(&mut self, id: &ExtensionId, enabled: bool) -> Option<bool> {
        let extension = self.extensions.iter().find(|extension| {
            extension.id == *id && extension.status.source != ExtensionSource::User
        })?;
        let mut running = self.extension_changes.running.iter();
        let running = running.find(|(running, _)| running == id);
        let is_enabled = running.map_or(extension.status.is_enabled, |(_, enabled)| *enabled);
        self.extension_changes.failed.retain(|failed| failed != id);
        let id = id.0.clone();
        self.data.settings.update(|settings| {
            settings.extension_decisions.insert(id, enabled);
        });
        Some(is_enabled)
    }

    fn decision(&self, id: &ExtensionId) -> Option<bool> {
        let decisions = &self.data.settings.get().extension_decisions;
        decisions.get(&id.0).copied()
    }

    /// Whether the extension may run.
    fn is_wanted(&self, extension: &Extension) -> bool {
        match extension.status.source {
            ExtensionSource::User | ExtensionSource::Program { is_confirmed: true } => true,
            ExtensionSource::Program {
                is_confirmed: false,
            } => self.decision(&extension.id) == Some(true),
        }
    }

    fn report_external_extensions(&self) {
        self.emit_to_all(&UiEvent::ExternalExtensionsChanged {
            extensions: self.external_extensions(),
        });
    }
}

fn status(extension: &Extension) -> (ExtensionId, bool) {
    (extension.id.clone(), extension.status.is_enabled)
}
