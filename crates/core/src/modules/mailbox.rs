//! What the threads of modules ask of the UI thread.

use std::{
    mem::take,
    sync::{Arc, Mutex, OnceLock, PoisonError, mpsc::Sender},
};

use meow_module_api::{
    network::{FetchId, FetchRequest},
    tabs::NewTab,
    ui::{CommandState, MenuItem, SurfaceId},
};
use meow_ui_protocol::{ColorMode, DownloadAction, DownloadId, EntryName, TabId};

use super::allowance::Kept;
use crate::{ModulePlace, PageCommand, WindowId};

/// Work for the UI thread. `module` is the number of the module that asks.
pub(crate) enum Task {
    OpenTab {
        tab: NewTab,
        opened: Sender<TabId>,
    },
    ChangeTab(TabId, TabAction),
    /// Moves tabs into the entry with this name, or back into the bar.
    GatherTabs {
        tabs: Vec<TabId>,
        name: Option<EntryName>,
    },
    CloseUnused {
        tabs: Vec<TabId>,
        notice_minutes: u32,
    },
    RunInPage {
        module: usize,
        tab: TabId,
        command: PageCommand,
        kept: Kept,
    },
    /// The scripts that belong into every page are different now.
    UpdatePageScripts,
    /// Changes how a command looks, everywhere or in one tab. In a tab, none takes that back.
    SetCommandState {
        module: usize,
        command: String,
        tab: Option<TabId>,
        state: Option<CommandState>,
        kept: Kept,
    },
    /// The module broke down and does nothing any more.
    ModuleEnded {
        module: usize,
    },
    /// The module changed its own settings.
    SaveSettings {
        module: usize,
    },
    Fetch {
        module: usize,
        id: FetchId,
        request: FetchRequest,
        kept: Kept,
    },
    CancelFetch(FetchId),
    SetColorMode(ColorMode),
    /// Opens the page of a module or switches to it.
    OpenPage {
        address: String,
        opened: Sender<TabId>,
    },
    /// Opens the panel of a button. The answer is whether the button is there.
    OpenPanel {
        module: usize,
        command: String,
        window: Option<WindowId>,
        surface: SurfaceId,
        opened: Sender<bool>,
    },
    CloseSurface(ModulePlace),
    /// Replaces the entries for a command in menus.
    SetMenu {
        module: usize,
        command: String,
        items: Vec<MenuItem>,
        kept: Kept,
    },
    SendToPages {
        module: Arc<str>,
        places: Vec<ModulePlace>,
        /// For the script that Meow adds to these pages.
        message: String,
        kept: Kept,
    },
    StartDownload {
        address: String,
        started: Sender<DownloadId>,
    },
    ControlDownload(DownloadId, DownloadAction),
}

pub(crate) enum TabAction {
    Close,
    Activate,
    /// To a position among all tabs.
    Move(u32),
    Pin(bool),
    /// Ends the page unless it is in use.
    Sleep,
    /// Loads the page of a sleeping tab.
    Wake,
    Navigate(String),
    Reload,
    Stop,
    Back,
    Forward,
}

type Wake = Box<dyn Fn() + Send + Sync>;

/// Collects tasks. Modules already start while there is no UI thread that could take them.
#[derive(Default)]
pub(crate) struct Mailbox {
    /// With the part of the module's allowance that a task takes while it waits.
    tasks: Mutex<Vec<(Task, Kept)>>,
    wake: OnceLock<Wake>,
}

impl Mailbox {
    pub(crate) fn post(&self, task: Task, kept: Kept) {
        let was_empty = {
            let mut tasks = self.tasks.lock().unwrap_or_else(PoisonError::into_inner);
            tasks.push((task, kept));
            tasks.len() == 1
        };
        if let Some(wake) = self.wake.get().filter(|_| was_empty) {
            wake();
        }
    }

    /// Calls `wake` now and from then on whenever there is something to [`Self::take`].
    pub(crate) fn connect(&self, wake: Wake) {
        self.wake.get_or_init(|| wake)();
    }

    pub(crate) fn take(&self) -> Vec<Task> {
        let tasks = take(&mut *self.tasks.lock().unwrap_or_else(PoisonError::into_inner));
        tasks.into_iter().map(|(task, _)| task).collect()
    }
}
