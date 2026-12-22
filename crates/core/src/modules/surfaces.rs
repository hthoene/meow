//! Which pages and panels of modules are open.

use std::sync::{Mutex, MutexGuard, PoisonError};

use meow_module_api::{
    Event,
    contribute::{Panel, PanelPlacement},
    ui::{SurfaceId, SurfaceMessage},
};
use meow_ui_protocol::TabId;

use super::{Modules, own_pages};
use crate::ModulePlace;

/// Modules ask on their own threads. The UI thread keeps the list up to date.
#[derive(Default)]
pub(crate) struct Surfaces(Mutex<Vec<Surface>>);

struct Surface {
    id: SurfaceId,
    module: usize,
    /// Path of the page or name of the panel.
    name: String,
    place: ModulePlace,
}

impl Surfaces {
    /// Remembers what is open at a place, instead of what was there before.
    pub(super) fn open(&self, place: ModulePlace, module: usize, name: &str, id: SurfaceId) {
        let mut surfaces = self.lock();
        surfaces.retain(|surface| surface.place != place);
        surfaces.push(Surface {
            id,
            module,
            name: name.to_owned(),
            place,
        });
    }

    pub(super) fn forget(&self, place: ModulePlace) {
        self.lock().retain(|surface| surface.place != place);
    }

    pub(super) fn find(&self, module: usize, id: SurfaceId) -> Option<ModulePlace> {
        let surfaces = self.lock();
        let mut own = surfaces.iter().filter(|surface| surface.module == module);
        own.find(|surface| surface.id == id)
            .map(|surface| surface.place)
    }

    pub(super) fn named(&self, module: usize, name: &str) -> Vec<ModulePlace> {
        let surfaces = self.lock();
        let named = surfaces
            .iter()
            .filter(|surface| surface.module == module && surface.name == name);
        named.map(|surface| surface.place).collect()
    }

    /// What a module shows at a place, with its name.
    pub(super) fn at(&self, place: ModulePlace, module: usize) -> Option<(SurfaceId, String)> {
        let surfaces = self.lock();
        let mut own = surfaces.iter().filter(|surface| surface.module == module);
        let surface = own.find(|surface| surface.place == place)?;
        Some((surface.id, surface.name.clone()))
    }

    /// All places with the module that uses them.
    pub(super) fn all(&self) -> Vec<(ModulePlace, usize)> {
        let surfaces = self.lock();
        surfaces
            .iter()
            .map(|surface| (surface.place, surface.module))
            .collect()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Surface>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Modules {
    /// The declared page of a module at an address, with the position of the module.
    fn own_page(&self, address: &str) -> Option<(usize, &str)> {
        let (module, path) = own_pages::split(address)?;
        let index = self.find(module)?;
        let mut pages = self.running.get(&index)?.manifest.contributes.pages.iter();
        Some((index, &pages.find(|page| page.path == path)?.path))
    }

    /// The panel that a button opens, with its address.
    pub(crate) fn panel_of(&self, module: usize, command: &str) -> Option<(String, String)> {
        let name = self.find_button(module, command)?.panel.as_ref()?;
        let manifest = &self.running.get(&module)?.manifest;
        let mut panels = manifest.contributes.panels.iter();
        let panel = panels.find(|panel| panel.id == *name && can_open(panel))?;
        Some((name.clone(), own_pages::address(&manifest.id, &panel.file)))
    }

    /// `id` is the one that the module already knows, if it opened the panel.
    pub(crate) fn open_surface(
        &self,
        place: ModulePlace,
        module: usize,
        name: &str,
        id: Option<SurfaceId>,
    ) {
        let id = id.unwrap_or_else(|| self.shared.next_surface());
        self.shared.surfaces.open(place, module, name, id);
    }

    pub(crate) fn forget_surface(&self, place: ModulePlace) {
        self.shared.surfaces.forget(place);
    }

    /// Notices when a tab shows another page. The same page keeps its identifier.
    pub(crate) fn update_surface(&self, tab: TabId, address: &str) {
        let place = ModulePlace::Tab(tab);
        let Some((module, name)) = self.own_page(address) else {
            return self.forget_surface(place);
        };
        let known = self.shared.surfaces.at(place, module);
        if known.is_none_or(|(_, known)| known != name) {
            self.open_surface(place, module, name, None);
        }
    }

    /// Where a module shows something.
    pub(crate) fn places_of(&self, module: usize) -> Vec<ModulePlace> {
        let surfaces = self.shared.surfaces.all().into_iter();
        let own = surfaces.filter(|(_, owner)| *owner == module);
        own.map(|(place, _)| place).collect()
    }

    /// All open pages and panels with the name of their module.
    pub(crate) fn surfaces(&self) -> Vec<(ModulePlace, String)> {
        let surfaces = self.shared.surfaces.all().into_iter();
        let named = surfaces.filter_map(|(place, module)| {
            Some((place, self.running.get(&module)?.manifest.id.clone()))
        });
        named.collect()
    }

    /// Passes a message on to the module whose page is at this address.
    pub(crate) fn receive_from_page(&self, place: ModulePlace, address: &str, json: String) {
        if let ModulePlace::Tab(tab) = place {
            // The page may send something before the tab reports its address.
            self.update_surface(tab, address);
        }
        let module = own_pages::split(address).and_then(|(module, _)| self.find(module));
        let Some(module) = module else { return };
        if let Some((surface, name)) = self.shared.surfaces.at(place, module) {
            let message = SurfaceMessage::new(surface, name, json);
            self.send(module, Event::SurfaceMessage(message));
        }
    }
}

/// Meow has no place for the others.
pub(super) fn can_open(panel: &Panel) -> bool {
    panel.placement == PanelPlacement::Popup
}
