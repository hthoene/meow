//! Tabs, windows, web pages and own surfaces, forwarded to the browser.

use meow_module_api::{
    pages::{ScriptRunId, StyleId},
    tabs::{TabId, WindowId, WindowState},
    ui::{SuggestionQueryId, SurfaceId},
};

use crate::{
    bindings::{pages, tabs, types::Error, ui, windows},
    convert::all,
    parse,
    state::State,
};

type Result<T> = std::result::Result<T, Error>;

const fn tab(id: u64) -> TabId {
    TabId::from_raw(id)
}

const fn window(id: u64) -> WindowId {
    WindowId::from_raw(id)
}

impl tabs::Host for State {
    fn list(&mut self, only: Option<u64>) -> Result<Vec<tabs::TabInfo>> {
        Ok(all(self.context.tabs()?.list(only.map(window))?))
    }

    fn get(&mut self, id: u64) -> Result<tabs::TabInfo> {
        Ok(self.context.tabs()?.get(tab(id))?.into())
    }

    fn create(&mut self, new: tabs::NewTab) -> Result<u64> {
        Ok(self.context.tabs()?.create(new.into())?.raw())
    }

    fn close(&mut self, id: u64) -> Result<()> {
        Ok(self.context.tabs()?.close(tab(id))?)
    }

    fn activate(&mut self, id: u64) -> Result<()> {
        Ok(self.context.tabs()?.activate(tab(id))?)
    }

    fn move_to(&mut self, id: u64, target: u64, index: u32) -> Result<()> {
        Ok(self
            .context
            .tabs()?
            .move_to(tab(id), window(target), index)?)
    }

    fn navigate(&mut self, id: u64, url: String) -> Result<()> {
        Ok(self.context.tabs()?.navigate(tab(id), &url)?)
    }

    fn reload(&mut self, id: u64, bypass_cache: bool) -> Result<()> {
        Ok(self.context.tabs()?.reload(tab(id), bypass_cache)?)
    }

    fn stop(&mut self, id: u64) -> Result<()> {
        Ok(self.context.tabs()?.stop(tab(id))?)
    }

    fn go(&mut self, id: u64, steps: i32) -> Result<()> {
        Ok(self.context.tabs()?.go(tab(id), steps)?)
    }

    fn set_pinned(&mut self, id: u64, pinned: bool) -> Result<()> {
        Ok(self.context.tabs()?.set_pinned(tab(id), pinned)?)
    }

    fn set_muted(&mut self, id: u64, muted: bool) -> Result<()> {
        Ok(self.context.tabs()?.set_muted(tab(id), muted)?)
    }

    fn set_zoom(&mut self, id: u64, factor: f64) -> Result<()> {
        Ok(self.context.tabs()?.set_zoom(tab(id), factor)?)
    }

    fn sleep(&mut self, id: u64) -> Result<()> {
        Ok(self.context.tabs()?.sleep(tab(id))?)
    }

    fn wake(&mut self, id: u64) -> Result<()> {
        Ok(self.context.tabs()?.wake(tab(id))?)
    }

    fn memory(&mut self, id: u64) -> Result<u64> {
        Ok(self.context.tabs()?.memory(tab(id))?)
    }

    fn capture_state(&mut self, id: u64) -> Result<Vec<u8>> {
        Ok(self.context.tabs()?.capture_state(tab(id))?.0)
    }
}

impl windows::Host for State {
    fn list(&mut self) -> Result<Vec<windows::WindowInfo>> {
        Ok(all(self.context.windows()?.list()?))
    }

    fn get(&mut self, id: u64) -> Result<windows::WindowInfo> {
        Ok(self.context.windows()?.get(window(id))?.into())
    }

    fn create(&mut self, new: windows::NewWindow) -> Result<u64> {
        let new = parse::new_window(new)?;
        Ok(self.context.windows()?.create(new)?.raw())
    }

    fn close(&mut self, id: u64) -> Result<()> {
        Ok(self.context.windows()?.close(window(id))?)
    }

    fn focus(&mut self, id: u64) -> Result<()> {
        Ok(self.context.windows()?.focus(window(id))?)
    }

    fn set_state(&mut self, id: u64, state: String) -> Result<()> {
        let state = parse::name(WindowState::parse, "window state", &state)?;
        Ok(self.context.windows()?.set_state(window(id), state)?)
    }

    fn set_bounds(&mut self, id: u64, bounds: windows::Bounds) -> Result<()> {
        Ok(self
            .context
            .windows()?
            .set_bounds(window(id), bounds.into())?)
    }
}

impl pages::Host for State {
    fn add_script(&mut self, script: pages::PageScript) -> Result<()> {
        let script = parse::page_script(script)?;
        Ok(self.context.pages()?.add_script(script)?)
    }

    fn remove_script(&mut self, id: String) -> Result<()> {
        Ok(self.context.pages()?.remove_script(&id)?)
    }

    fn run_script(&mut self, id: u64, run: pages::ScriptRun) -> Result<u64> {
        let run = parse::script_run(run)?;
        Ok(self
            .context
            .pages()?
            .run_script(tab(id), run)
            .map(ScriptRunId::raw)?)
    }

    fn insert_style(&mut self, id: u64, css: String) -> Result<u64> {
        Ok(self
            .context
            .pages()?
            .insert_style(tab(id), &css)
            .map(StyleId::raw)?)
    }

    fn remove_style(&mut self, id: u64, style: u64) -> Result<()> {
        Ok(self
            .context
            .pages()?
            .remove_style(tab(id), StyleId::from_raw(style))?)
    }

    fn post_message(&mut self, id: u64, json: String) -> Result<()> {
        Ok(self.context.pages()?.post_message(tab(id), &json)?)
    }
}

impl ui::Host for State {
    fn set_command_state(&mut self, command: String, state: ui::CommandState) -> Result<()> {
        Ok(self
            .context
            .ui()?
            .set_command_state(&command, state.into())?)
    }

    fn set_tab_command_state(
        &mut self,
        command: String,
        id: u64,
        state: Option<ui::CommandState>,
    ) -> Result<()> {
        let state = state.map(Into::into);
        Ok(self
            .context
            .ui()?
            .set_tab_command_state(&command, tab(id), state)?)
    }

    fn set_menu(&mut self, command: String, items: Vec<ui::MenuItem>) -> Result<()> {
        let items = parse::menu(items)?;
        Ok(self.context.ui()?.set_menu(&command, items)?)
    }

    fn open_page(&mut self, path: String) -> Result<u64> {
        Ok(self.context.ui()?.open_page(&path)?.raw())
    }

    fn open_panel(&mut self, panel: String, target: Option<u64>) -> Result<u64> {
        Ok(self
            .context
            .ui()?
            .open_panel(&panel, target.map(window))?
            .raw())
    }

    fn close(&mut self, surface: u64) -> Result<()> {
        Ok(self.context.ui()?.close(SurfaceId::from_raw(surface))?)
    }

    fn post_message(&mut self, surface: u64, json: String) -> Result<()> {
        Ok(self
            .context
            .ui()?
            .post_message(SurfaceId::from_raw(surface), &json)?)
    }

    fn broadcast(&mut self, name: String, json: String) -> Result<()> {
        Ok(self.context.ui()?.broadcast(&name, &json)?)
    }

    fn suggest(&mut self, query: u64, suggestions: Vec<ui::Suggestion>) -> Result<()> {
        let query = SuggestionQueryId::from_raw(query);
        Ok(self.context.ui()?.suggest(query, all(suggestions))?)
    }
}
