//! Moves tabs to other windows of the profile. Their pages stay as they are.

use meow_ui_protocol::{
    DragImage as ShownImage, IncomingTab, OtherWindow, Point, TabId, TabTransfer, TransferCommand,
    UiEvent,
};

use super::{Profile, tabs::position};
use crate::{
    Area, WindowId, WindowPlace,
    engine::{DragImage, Engine, WindowContent},
    tabs::Place,
    window::Window,
};

/// How far the pointer is inside a window that opens there. It is above the tab then.
const GRIP: (i32, i32) = (60, 24);

/// A tab that the user drags outside of its bar.
pub(super) struct DraggedTab {
    id: TabId,
    /// Where it comes from.
    window: WindowId,
    pointer: Point,
    /// The width and height of its image.
    size: (f64, f64),
    /// On the desktop.
    spot: (i32, i32),
    /// The other window whose interface is there.
    over: Option<(WindowId, Point)>,
    /// Whether the image can appear.
    is_drawn: bool,
}

impl<E: Engine> Profile<E> {
    pub(super) fn transfer_command(&mut self, window: WindowId, command: TransferCommand) {
        match command {
            TransferCommand::Drag {
                id,
                pointer,
                width,
                height,
            } => self.drag_outside(window, id, pointer, (width, height)),
            TransferCommand::Drop => self.drop_outside(window),
            TransferCommand::Cancel => self.forget_drag_from(window),
            TransferCommand::Take { before } => self.take_dropped(window, before),
            TransferCommand::DescribeImage => self.describe_drag_image(window),
            TransferCommand::Move { id, window: target } => {
                self.close_menu(window);
                match target {
                    Some(target) => self.move_to_window(id, target, Place::End),
                    None => self.move_to_new_window(id, None),
                }
            }
        }
    }

    pub(super) fn has_several_tabs(&self, id: WindowId) -> bool {
        self.window(id)
            .is_some_and(|window| window.tabs.all().len() > 1)
    }

    pub(super) fn describe_transfer(&self, window: WindowId) -> TabTransfer {
        if !self.engine().can_move_tabs() {
            TabTransfer::Impossible
        } else if !self.other_windows(window).is_empty() {
            TabTransfer::Windows
        } else if self.has_several_tabs(window) {
            TabTransfer::NewWindow
        } else {
            TabTransfer::Nowhere
        }
    }

    /// Those that can take a tab, the one that was used last first.
    pub(super) fn other_windows(&self, id: WindowId) -> Vec<OtherWindow> {
        let others = self.browser_windows().filter(|window| window.id != id);
        let open = others.filter(|window| window.shown && window.closing.is_none());
        let described = open.filter_map(|window| {
            Some(OtherWindow {
                id: window.id,
                tab: window.tabs.get(window.tabs.active()?)?.shown.clone(),
                others: position(window.tabs.all().len().saturating_sub(1)),
            })
        });
        described.collect()
    }

    fn drag_outside(&mut self, window: WindowId, id: TabId, pointer: Point, size: (f64, f64)) {
        if self.window_of(id) != Some(window) || !self.engine().can_move_tabs() {
            return;
        }
        if self.dragged.as_ref().is_none_or(|dragged| dragged.id != id) {
            self.end_drag();
            self.engine().control_drag_image(window, DragImage::Prepare);
        }
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        let spot = self.engine().locate(window, pointer, &windows);
        let over = spot.interface.filter(|(over, _)| {
            let over = self.window(*over).filter(|over| over.id != window);
            over.is_some_and(|over| over.shown && over.closing.is_none() && over.app.is_none())
        });
        let before = self.dragged.take();
        let left = before.as_ref().and_then(|dragged| dragged.over);
        if let Some((left, _)) = left.filter(|(left, _)| Some(*left) != over.map(|(id, _)| id)) {
            self.emit(left, &UiEvent::TabIncoming { tab: None });
        }
        self.dragged = Some(DraggedTab {
            id,
            window,
            pointer,
            size,
            spot: spot.desktop,
            over,
            is_drawn: before.is_some_and(|dragged| dragged.is_drawn),
        });
        self.tell_incoming(false);
        self.show_drag_image();
    }

    /// Tells the window below the pointer about the tab.
    fn tell_incoming(&self, dropped: bool) {
        if let Some(dragged) = &self.dragged
            && let Some((over, pointer)) = dragged.over
            && let Some(tab) = self.tab(dragged.id)
        {
            let tab = Some(IncomingTab {
                pointer,
                pinned: tab.shown.pinned,
                dropped,
            });
            self.emit(over, &UiEvent::TabIncoming { tab });
        }
    }

    fn show_drag_image(&self) {
        if let Some(dragged) = self.dragged.as_ref().filter(|dragged| dragged.is_drawn) {
            let (width, height) = dragged.size;
            let image = DragImage::Show {
                pointer: dragged.pointer,
                width,
                height,
            };
            self.engine().control_drag_image(dragged.window, image);
        }
    }

    fn describe_drag_image(&mut self, window: WindowId) {
        let dragged = self.dragged.as_ref();
        let Some(tab) = dragged.and_then(|dragged| self.tab(dragged.id)) else {
            return;
        };
        let image = ShownImage {
            appearance: self.data.settings.get().appearance.clone(),
            tab: tab.shown.clone(),
        };
        let image = Box::new(image);
        self.emit(window, &UiEvent::DragImage { image });
        if let Some(dragged) = &mut self.dragged {
            dragged.is_drawn = true;
        }
        self.show_drag_image();
    }

    /// Only the interface below the pointer knows between which tabs that is, so it answers then.
    fn drop_outside(&mut self, window: WindowId) {
        let dragged = self.dragged.as_ref();
        let Some(dragged) = dragged.filter(|dragged| dragged.window == window) else {
            return;
        };
        let (id, spot) = (dragged.id, dragged.spot);
        if dragged.over.is_some() {
            self.engine().control_drag_image(window, DragImage::Close);
            self.tell_incoming(true);
            return;
        }
        if self.has_several_tabs(window) {
            self.end_drag();
            let place = self.window(window).and_then(|window| window.place.as_ref());
            let place = place.map(|place| place_at(spot, place));
            self.move_to_new_window(id, place);
        } else {
            self.return_dragged();
        }
    }

    /// The tab appears again where it was.
    fn return_dragged(&mut self) {
        let dragged = self.dragged.as_ref();
        let place = dragged.map(|dragged| (dragged.window, dragged.id));
        self.end_drag();
        if let Some((window, id)) = place
            && let Some(source) = self.window(window)
            && let Some(index) = source.tabs.index_of(id)
        {
            let index = position(index);
            self.emit(window, &UiEvent::TabMoved { id, index });
        }
    }

    fn take_dropped(&mut self, window: WindowId, before: Option<TabId>) {
        let is_over = |dragged: &DraggedTab| dragged.over.is_some_and(|(over, _)| over == window);
        let Some(id) = self.dragged.as_ref().filter(|dragged| is_over(dragged)) else {
            return;
        };
        let id = id.id;
        let tabs = self.window(window).map(|window| &window.tabs);
        let index = tabs.and_then(|tabs| tabs.index_of(before?));
        self.move_to_window(id, window, index.map_or(Place::End, Place::At));
        self.return_dragged();
    }

    fn end_drag(&mut self) {
        if let Some(dragged) = self.dragged.take() {
            self.engine()
                .control_drag_image(dragged.window, DragImage::Close);
            if let Some((over, _)) = dragged.over {
                self.emit(over, &UiEvent::TabIncoming { tab: None });
            }
        }
    }

    pub(super) fn forget_drag_from(&mut self, window: WindowId) {
        let dragged = self.dragged.as_ref();
        if dragged.is_some_and(|dragged| dragged.window == window) {
            self.end_drag();
        }
    }

    /// The window is gone.
    pub(super) fn forget_drag_with(&mut self, window: WindowId) {
        self.forget_drag_from(window);
        let dragged = self.dragged.as_mut();
        if dragged
            .is_some_and(|dragged| dragged.over.take_if(|(over, _)| *over == window).is_some())
        {
            self.return_dragged();
        }
    }

    pub(super) fn forget_drag_of(&mut self, tab: TabId) {
        let dragged = self.dragged.as_ref();
        if dragged.is_some_and(|dragged| dragged.id == tab) {
            self.end_drag();
        }
    }

    fn move_to_new_window(&mut self, tab: TabId, place: Option<WindowPlace>) {
        let source = self.window_of(tab);
        if !source.is_some_and(|source| self.has_several_tabs(source)) {
            return;
        }
        let content = WindowContent::Browser;
        let id = self.engine().open_window(self.id(), content, place.clone());
        let window = Window {
            place,
            ..Window::new(id)
        };
        self.windows.insert(0, window);
        self.move_to_window(tab, id, Place::End);
    }

    /// Moves a tab and shows it there. A window without tabs closes.
    fn move_to_window(&mut self, id: TabId, target: WindowId, place: Place) {
        let source = self.window_of(id).filter(|source| *source != target);
        let is_open = self
            .window(target)
            .is_some_and(|window| window.closing.is_none() && window.app.is_none());
        let Some(source) = source.filter(|_| is_open && self.engine().can_move_tabs()) else {
            return;
        };
        self.keep_window(source);
        let Some(window) = self.window_mut(source) else {
            return;
        };
        let was_active = window.tabs.active() == Some(id);
        let Some((_, mut tab)) = window.tabs.remove(id) else {
            return;
        };
        let is_empty = window.tabs.all().is_empty();
        self.emit(source, &UiEvent::TabClosed { id });
        if was_active && !is_empty {
            // Before the page goes, so that nothing flashes below it.
            self.show_active(source);
        }
        if tab.is_in_engine {
            self.engine().move_tab(id, target);
        }
        tab.is_new_there = true;
        tab.shown.group = None;
        self.put(target, tab, place);
        self.arrange(source);
        self.arrange(target);
        if self.window(target).is_some_and(|window| window.shown) {
            self.engine().focus_window(target);
        }
        self.activate(id);
        if is_empty {
            self.close_window(source);
        }
    }
}

/// The place of a new window at this point of the desktop, as large as the one that the tab left.
fn place_at((x, y): (i32, i32), left: &WindowPlace) -> WindowPlace {
    WindowPlace {
        area: Area {
            x: x.saturating_sub(GRIP.0),
            y: y.saturating_sub(GRIP.1),
            ..left.area
        },
        maximized: false,
        screens: left.screens.clone(),
    }
}
