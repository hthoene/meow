//! Installs and manages the add-ons of a profile, as the user wishes.

use std::{
    io,
    sync::mpsc::{Receiver, Sender, channel},
};

use meow_addon_file::{AddOnFile, EXTENSION};
use meow_module_api::Manifest;
use meow_ui_protocol::{AddOnInstallation, AddOnProblem, UiCommand, UiEvent};
use tracing::warn;

use super::Profile;
use crate::{
    Engine, ModulePlace, ProfileFolder,
    add_ons::{AddOnStore, describe_offer, read},
};

/// How dialogs for files name what they show, in every language.
const KIND: &str = "Meow";

pub(super) struct ProfileAddOns {
    /// None for private windows.
    store: Option<AddOnStore>,
    installation: Installation,
    last_offer: u32,
    /// What other threads have done.
    reports: (Sender<Report>, Receiver<Report>),
}

/// The file that the user is about to install. It stays in memory until they decide, so what they agree to
/// is what gets installed.
enum Installation {
    Idle,
    /// The dialog of the system is open.
    Choosing,
    Checking,
    Offered {
        number: u32,
        file: Box<AddOnFile>,
    },
    Installing,
}

enum Report {
    Chosen { is_file: bool },
    Checked(Box<Result<AddOnFile, AddOnProblem>>),
    Installed(Box<Manifest>, io::Result<()>),
}

impl ProfileAddOns {
    pub(super) fn new(folder: &ProfileFolder) -> Self {
        let store = folder.add_ons();
        Self {
            store: store.map(|store| AddOnStore::new(store, folder.modules())),
            installation: Installation::Idle,
            last_offer: 0,
            reports: channel(),
        }
    }
}

impl<E: Engine> Profile<E> {
    pub(super) fn add_on_command(&mut self, command: UiCommand) {
        match command {
            UiCommand::ChooseAddOn => self.choose_add_on(),
            UiCommand::AcceptAddOn { number } => self.install_add_on(number),
            UiCommand::DeclineAddOn { number } => {
                if self.take_offer(number).is_some() {
                    self.show_installation();
                }
            }
            UiCommand::SetAddOnEnabled { id, enabled } => self.set_add_on_enabled(&id, enabled),
            UiCommand::RestartAddOn { id } => self.restart_add_on(&id),
            UiCommand::RemoveAddOn { id } => self.remove_add_on(&id),
            _ => {}
        }
    }

    /// Opens the dialog of the system, unless there is already something to decide.
    fn choose_add_on(&mut self) {
        if !matches!(self.add_ons.installation, Installation::Idle) {
            return;
        }
        self.add_ons.installation = Installation::Choosing;
        let reports = self.add_ons.reports.0.clone();
        let wake = self.engine().waker(self.id());
        let report = move |report| {
            // The profile may have closed.
            let _ = reports.send(report);
            wake();
        };
        let environment = &self.shared.environment;
        let runner = environment.add_ons;
        let chosen = Box::new(move |path: Option<std::path::PathBuf>| {
            let is_file = path.is_some();
            report(Report::Chosen { is_file });
            if let Some(path) = path {
                report(Report::Checked(Box::new(read(&path, runner))));
            }
        });
        environment.file_opener.choose_file(KIND, EXTENSION, chosen);
    }

    /// Goes on with what other threads have done.
    pub(super) fn continue_installation(&mut self) {
        while let Ok(report) = self.add_ons.reports.1.try_recv() {
            match report {
                Report::Chosen { is_file } => {
                    self.add_ons.installation = if is_file {
                        Installation::Checking
                    } else {
                        Installation::Idle
                    };
                    self.show_installation();
                }
                Report::Checked(checked) => match checked.and_then(|file| self.check(file)) {
                    Ok(file) => self.offer(file),
                    Err(problem) => self.fail(problem),
                },
                Report::Installed(manifest, Ok(())) => self.use_installed(*manifest),
                Report::Installed(_, Err(_)) => self.fail(AddOnProblem::NotStored),
            }
        }
    }

    /// Whether the add-on fits this profile.
    fn check(&self, file: AddOnFile) -> Result<AddOnFile, AddOnProblem> {
        let modules = &self.data.modules;
        if modules.is_taken(&file.manifest().id) {
            Err(AddOnProblem::IdTaken)
        } else if modules.can_install(file.manifest()) {
            Ok(file)
        } else {
            Err(AddOnProblem::NeedsNewerMeow)
        }
    }

    fn offer(&mut self, file: AddOnFile) {
        self.add_ons.last_offer += 1;
        self.add_ons.installation = Installation::Offered {
            number: self.add_ons.last_offer,
            file: Box::new(file),
        };
        self.show_installation();
    }

    /// Ends the installation. The interface hears about the result once.
    fn finish(&mut self, result: AddOnInstallation) {
        self.add_ons.installation = Installation::Idle;
        self.emit_to_all(&UiEvent::AddOnInstallationChanged {
            installation: result,
        });
    }

    fn fail(&mut self, problem: AddOnProblem) {
        self.finish(AddOnInstallation::Failed { problem });
    }

    /// The file behind an offer, which is over then. None if it is another one by now.
    fn take_offer(&mut self, wanted: u32) -> Option<Box<AddOnFile>> {
        let installation = &mut self.add_ons.installation;
        match std::mem::replace(installation, Installation::Idle) {
            Installation::Offered { number, file } if number == wanted => Some(file),
            other => {
                *installation = other;
                None
            }
        }
    }

    fn install_add_on(&mut self, number: u32) {
        let Some(file) = self.take_offer(number) else {
            return;
        };
        let reports = self.add_ons.reports.0.clone();
        let wake = self.engine().waker(self.id());
        let Some(store) = &mut self.add_ons.store else {
            return;
        };
        let manifest = Box::new(file.manifest().clone());
        let id = manifest.id.clone();
        store.install(&id, file.into_bytes(), move |result| {
            // The profile may have closed. Then the add-on starts with its next opening.
            let _ = reports.send(Report::Installed(manifest, result));
            wake();
        });
        self.add_ons.installation = Installation::Installing;
        self.show_installation();
    }

    /// Runs the stored version instead of an older one.
    fn use_installed(&mut self, manifest: Manifest) {
        let Some(store) = &self.add_ons.store else {
            return;
        };
        let file = store.file(&manifest.id);
        let shown = manifest.localized(&self.data.modules.language());
        let places = self.places_of(&manifest.id);
        let settings = self.data.settings.get();
        self.data.modules.install(manifest, file, settings);
        self.show_changed_modules();
        for place in places {
            match place {
                ModulePlace::Tab(tab) => self.engine().reload(tab),
                ModulePlace::Panel(window) => self.engine().close_popup(window),
            }
        }
        self.finish(AddOnInstallation::Done {
            name: shown.name,
            version: shown.version,
        });
    }

    fn set_add_on_enabled(&mut self, id: &str, enabled: bool) {
        if self.data.modules.installed(id).is_none() {
            return;
        }
        let places = self.places_of(id);
        self.data.settings.update(|settings| {
            if enabled {
                settings.disabled_add_ons.remove(id);
            } else {
                settings.disabled_add_ons.insert(id.to_owned());
            }
        });
        if self.data.modules.module_of(id).is_some() != enabled {
            self.restart_add_on(id);
        }
        if !enabled {
            self.close_places(places);
        }
    }

    fn restart_add_on(&mut self, id: &str) {
        let settings = self.data.settings.get();
        self.data.modules.restart_add_on(id, settings);
        self.show_changed_modules();
    }

    fn remove_add_on(&mut self, id: &str) {
        if matches!(self.add_ons.installation, Installation::Installing) {
            warn!("an add-on cannot be removed while one is being installed");
            return;
        }
        let places = self.places_of(id);
        let Some(storages) = self.data.modules.remove_add_on(id) else {
            return;
        };
        if let Some(store) = &mut self.add_ons.store {
            store.remove(id, storages);
        }
        self.data.settings.update(|settings| {
            settings.modules.remove(id);
            settings.module_buttons.reset(id);
            settings.shortcuts.forget_module(id);
            settings.disabled_add_ons.remove(id);
        });
        self.show_changed_modules();
        self.close_places(places);
    }

    /// Where an add-on shows its pages and panels.
    fn places_of(&self, id: &str) -> Vec<ModulePlace> {
        let modules = &self.data.modules;
        let module = modules.module_of(id);
        module.map_or_default(|module| modules.places_of(module))
    }

    /// Nobody answers the pages of an add-on that is gone.
    fn close_places(&mut self, places: Vec<ModulePlace>) {
        for place in places {
            match place {
                ModulePlace::Tab(tab) => self.close_tab(tab),
                ModulePlace::Panel(window) => self.engine().close_popup(window),
            }
        }
    }

    /// Shows everywhere that other modules run now.
    fn show_changed_modules(&mut self) {
        self.engine().update_isolated_scripts(self.id());
        self.update_all_module_buttons();
        self.show_modules();
        self.show_add_ons();
        self.renew_shortcuts();
    }

    pub(super) fn show_add_ons(&self) {
        let add_ons = self.data.modules.describe_add_ons();
        self.emit_to_all(&UiEvent::AddOnsChanged { add_ons });
    }

    pub(super) fn show_installation(&self) {
        let installation = self.describe_installation();
        self.emit_to_all(&UiEvent::AddOnInstallationChanged { installation });
    }

    pub(super) fn describe_installation(&self) -> AddOnInstallation {
        match &self.add_ons.installation {
            Installation::Idle | Installation::Choosing => AddOnInstallation::Idle,
            Installation::Checking => AddOnInstallation::Checking,
            Installation::Installing => AddOnInstallation::Installing,
            Installation::Offered { number, file } => {
                let (offered, modules) = (file.manifest(), &self.data.modules);
                let installed = modules.installed(&offered.id);
                let language = modules.language();
                let offer = describe_offer(*number, offered, installed, &language);
                AddOnInstallation::Offered {
                    offer: Box::new(offer),
                }
            }
        }
    }
}
