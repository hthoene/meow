//! The add-ons of the user among the modules.

use std::sync::Arc;

use meow_module_api::{Manifest, StopReason};
use meow_ui_protocol::{AddOn, AddOnState};
use tracing::error;

use super::{Allowance, Modules, own_pages, storage::ModuleStorage, worker::Message};
use crate::{
    ProfileFolder, Settings,
    add_ons::{ModuleSource, StoredAddOn, StoredAddOnFile, describe_access, load},
};

pub(super) struct InstalledAddOn {
    manifest: Manifest,
    file: Arc<StoredAddOnFile>,
    is_usable: bool,
    /// Its number among the modules, or none while it is switched off.
    module: Option<usize>,
}

impl Modules {
    pub(super) fn load_add_ons(&mut self, folder: &ProfileFolder, settings: &Settings) {
        let folder = folder.add_ons();
        let stored = folder.map_or_default(|folder| load(&folder, &self.folder));
        for add_on in stored {
            self.insert(add_on, settings);
        }
    }

    fn insert(&mut self, stored: StoredAddOn, settings: &Settings) {
        let StoredAddOn {
            manifest,
            file,
            is_damaged,
        } = stored;
        let is_usable = !is_damaged && self.can_install(&manifest);
        if !is_usable {
            error!(module = manifest.id, "an installed add-on cannot run");
        }
        let mut add_on = InstalledAddOn {
            manifest,
            file: Arc::new(file),
            is_usable,
            module: None,
        };
        if is_usable && !settings.disabled_add_ons.contains(&add_on.manifest.id) {
            add_on.module = Some(self.run(&add_on, settings));
        }
        self.add_ons.push(add_on);
        self.add_ons
            .sort_by(|one, other| one.manifest.id.cmp(&other.manifest.id));
    }

    fn run(&mut self, add_on: &InstalledAddOn, settings: &Settings) -> usize {
        let source = ModuleSource::AddOn {
            file: add_on.file.clone(),
            runner: self.runner,
            allowance: Allowance::for_add_on(),
        };
        self.add(source, add_on.manifest.clone(), settings)
    }

    /// Whether a part of Meow has this identifier.
    pub(crate) fn is_taken(&self, id: &str) -> bool {
        own_pages::RESERVED.contains(&id)
            || self.built_in.iter().any(|entry| entry.manifest().id == id)
    }

    /// Whether this Meow has everything the add-on needs.
    pub(crate) fn can_install(&self, manifest: &Manifest) -> bool {
        !self.is_taken(&manifest.id) && self.check(manifest).is_ok()
    }

    /// The manifest of an installed add-on, unless its file is damaged.
    pub(crate) fn installed(&self, id: &str) -> Option<&Manifest> {
        let add_on = self.find_add_on(id)?;
        Some(&add_on.manifest).filter(|manifest| !manifest.version.is_empty())
    }

    /// The number of an add-on while it is switched on.
    pub(crate) fn module_of(&self, id: &str) -> Option<usize> {
        self.find_add_on(id)?.module
    }

    fn find_add_on(&self, id: &str) -> Option<&InstalledAddOn> {
        self.add_ons.iter().find(|add_on| add_on.manifest.id == id)
    }

    /// Takes over an add-on whose file is stored, in place of an older version.
    pub(crate) fn install(
        &mut self,
        manifest: Manifest,
        file: StoredAddOnFile,
        settings: &Settings,
    ) {
        self.take_add_on(&manifest.id, StopReason::Update);
        let id = manifest.id.clone();
        let stored = StoredAddOn {
            manifest,
            file,
            is_damaged: false,
        };
        self.insert(stored, settings);
        self.start_add_on(&id);
    }

    /// Starts or stops an add-on, as the settings say. One that broke down starts again.
    pub(crate) fn restart_add_on(&mut self, id: &str, settings: &Settings) {
        let Some(add_on) = self.take_add_on(id, StopReason::Disabled) else {
            return;
        };
        let stored = StoredAddOn {
            is_damaged: !add_on.is_usable,
            manifest: add_on.manifest,
            file: (*add_on.file).clone(),
        };
        self.insert(stored, settings);
        self.start_add_on(id);
    }

    /// Ends an add-on for good. Returns what may still write into its data.
    pub(crate) fn remove_add_on(&mut self, id: &str) -> Option<Vec<Arc<ModuleStorage>>> {
        self.take_add_on(id, StopReason::Disabled)?;
        self.update_surroundings();
        Some(self.abandon(id).into_iter().collect())
    }

    fn take_add_on(&mut self, id: &str, reason: StopReason) -> Option<InstalledAddOn> {
        let mut add_ons = self.add_ons.iter();
        let position = add_ons.position(|add_on| add_on.manifest.id == id)?;
        let add_on = self.add_ons.remove(position);
        if let Some(module) = add_on.module {
            self.stop(module, reason);
        }
        Some(add_on)
    }

    fn start_add_on(&mut self, id: &str) {
        self.update_surroundings();
        let module = self.module_of(id);
        if let Some(module) = module.and_then(|module| self.running.get(&module)) {
            module.send(Message::Start);
        }
    }

    pub(crate) fn describe_add_ons(&self) -> Vec<AddOn> {
        let language = self.language();
        let add_ons = self.add_ons.iter().map(|add_on| {
            let shown = add_on.manifest.localized(&language);
            AddOn {
                access: describe_access(&add_on.manifest),
                state: self.state(add_on),
                id: shown.id,
                name: shown.name,
                version: shown.version,
                description: shown.description,
                author: shown.author,
            }
        });
        add_ons.collect()
    }

    fn state(&self, add_on: &InstalledAddOn) -> AddOnState {
        let module = add_on.module.and_then(|module| self.running.get(&module));
        match module {
            _ if !add_on.is_usable => AddOnState::Unusable,
            None => AddOnState::Off,
            Some(module) if module.has_ended => AddOnState::Failed,
            Some(_) => AddOnState::Running,
        }
    }
}
