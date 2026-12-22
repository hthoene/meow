//! Network, data and the system, forwarded to the browser.

use std::time::Duration;

use meow_module_api::{downloads::DownloadId, network::FetchId};

use crate::{
    bindings::{
        clipboard, downloads, http, network, notifications, settings, storage, themes, timers,
        types::Error,
    },
    convert::all,
    parse,
    state::State,
};

type Result<T> = std::result::Result<T, Error>;

const fn download(id: u64) -> DownloadId {
    DownloadId::from_raw(id)
}

impl network::Host for State {
    fn set_rules(&mut self, set: String, rules: Vec<network::Rule>) -> Result<()> {
        let rules = rules.into_iter().map(parse::rule).collect::<Result<_>>()?;
        Ok(self.context.network()?.set_rules(&set, rules)?)
    }
}

impl http::Host for State {
    fn fetch(&mut self, request: http::FetchRequest) -> Result<u64> {
        Ok(self.context.http()?.fetch(request.into())?.raw())
    }

    fn cancel(&mut self, request: u64) -> Result<()> {
        Ok(self.context.http()?.cancel(FetchId::from_raw(request))?)
    }
}

impl settings::Host for State {
    fn get(&mut self, key: String) -> Result<settings::SettingValue> {
        self.context.settings()?.get(&key)?.try_into()
    }

    fn set(&mut self, key: String, value: settings::SettingValue) -> Result<()> {
        Ok(self.context.settings()?.set(&key, value.into())?)
    }

    fn reset(&mut self, key: String) -> Result<()> {
        Ok(self.context.settings()?.reset(&key)?)
    }
}

impl storage::Host for State {
    fn get(&mut self, key: String) -> Result<Option<Vec<u8>>> {
        Ok(self.context.storage()?.get(&key)?)
    }

    fn scan(&mut self, options: storage::ScanOptions) -> Result<Vec<storage::Entry>> {
        Ok(all(self.context.storage()?.scan(options.into())?))
    }

    fn apply(&mut self, changes: Vec<storage::StorageChange>) -> Result<()> {
        Ok(self.context.storage()?.apply(all(changes))?)
    }
}

impl timers::Host for State {
    fn set(&mut self, name: String, delay_ms: u64, repeat: bool) -> Result<()> {
        Ok(self
            .context
            .timers()?
            .set(&name, Duration::from_millis(delay_ms), repeat)?)
    }

    fn clear(&mut self, name: String) -> Result<()> {
        Ok(self.context.timers()?.clear(&name)?)
    }
}

impl downloads::Host for State {
    fn list(&mut self) -> Result<Vec<downloads::DownloadInfo>> {
        Ok(all(self.context.downloads()?.list()?))
    }

    fn get(&mut self, id: u64) -> Result<downloads::DownloadInfo> {
        Ok(self.context.downloads()?.get(download(id))?.into())
    }

    fn start(&mut self, new: downloads::NewDownload) -> Result<u64> {
        let new = parse::new_download(new)?;
        Ok(self.context.downloads()?.start(new)?.raw())
    }

    fn pause(&mut self, id: u64) -> Result<()> {
        Ok(self.context.downloads()?.pause(download(id))?)
    }

    fn resume(&mut self, id: u64) -> Result<()> {
        Ok(self.context.downloads()?.resume(download(id))?)
    }

    fn cancel(&mut self, id: u64) -> Result<()> {
        Ok(self.context.downloads()?.cancel(download(id))?)
    }

    fn open(&mut self, id: u64) -> Result<()> {
        Ok(self.context.downloads()?.open(download(id))?)
    }

    fn reveal(&mut self, id: u64) -> Result<()> {
        Ok(self.context.downloads()?.reveal(download(id))?)
    }
}

impl notifications::Host for State {
    fn show(&mut self, notification: notifications::Notification) -> Result<()> {
        let notification = parse::notification(notification)?;
        Ok(self.context.notifications()?.show(notification)?)
    }

    fn dismiss(&mut self, id: String) -> Result<()> {
        Ok(self.context.notifications()?.dismiss(&id)?)
    }
}

impl themes::Host for State {
    fn current(&mut self) -> Result<themes::Theme> {
        Ok(self.context.themes()?.current()?.into())
    }

    fn list(&mut self) -> Result<Vec<themes::Theme>> {
        Ok(all(self.context.themes()?.list()?))
    }

    fn activate(&mut self, id: String) -> Result<()> {
        Ok(self.context.themes()?.activate(&id)?)
    }

    fn save(&mut self, theme: themes::Theme) -> Result<()> {
        let theme = parse::theme(theme)?;
        Ok(self.context.themes()?.save(theme)?)
    }

    fn remove(&mut self, id: String) -> Result<()> {
        Ok(self.context.themes()?.remove(&id)?)
    }
}

impl clipboard::Host for State {
    fn read_text(&mut self) -> Result<Option<String>> {
        Ok(self.context.read_clipboard()?)
    }

    fn write_text(&mut self, text: String) -> Result<()> {
        Ok(self.context.write_clipboard(&text)?)
    }
}
