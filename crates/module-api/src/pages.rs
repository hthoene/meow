//! Scripts, styles and messages in web pages, and content the module serves.

use std::{borrow::Cow, sync::Arc};

use crate::{
    error::{Error, Result},
    pattern::UrlPattern,
    tabs::TabId,
};

/// Content with its type, for own pages and for answers to requests.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Resource {
    /// MIME type such as `text/html`.
    pub mime: Cow<'static, str>,
    /// The content.
    pub body: Cow<'static, [u8]>,
}

redacted_debug!(Resource);

impl Resource {
    /// Creates content, usually from `include_bytes!`.
    pub fn new(mime: impl Into<Cow<'static, str>>, body: impl Into<Cow<'static, [u8]>>) -> Self {
        Self {
            mime: mime.into(),
            body: body.into(),
        }
    }
}

names! {
    /// When a script runs.
    #[derive(Default)]
    pub enum RunAt {
        /// Before the page's own scripts.
        DocumentStart = "document-start",
        /// When the document is complete, before images and frames.
        #[default]
        DocumentEnd = "document-end",
        /// When the page has loaded and the browser is idle.
        DocumentIdle = "document-idle",
    }
}

names! {
    /// Which JavaScript environment a script runs in.
    #[derive(Default)]
    pub enum ScriptWorld {
        /// Own variables, shared DOM. `meow.postMessage(value)` reaches the module and
        /// `meow.onMessage(callback)` receives from it.
        #[default]
        Isolated = "isolated",
        /// The page's own environment, without access to the module. The page can see and change
        /// everything in it.
        Page = "page",
    }
}

record! {
    /// Scripts and styles for all pages with certain addresses.
    pub struct PageScript {
        /// Name, unique within the module.
        id: String,
        /// Pages it applies to.
        matches: Vec<UrlPattern>,
        ;
        /// Pages it does not apply to although they match.
        excludes: Vec<UrlPattern>,
        /// JavaScript to run.
        script: String,
        /// CSS to add before the page is shown.
        style: String,
        /// When the script runs.
        run_at: RunAt,
        /// Where the script runs.
        world: ScriptWorld,
        /// Apply it to frames as well, each checked by its own address.
        all_frames: bool,
    }
}

record! {
    /// Code to run once in a tab.
    pub struct ScriptRun {
        /// JavaScript. The value of its last expression is the result, a promise is awaited.
        script: String,
        ;
        /// Where it runs.
        world: ScriptWorld,
    }
}

id! {
    /// Code started with [`Pages::run_script`].
    pub struct ScriptRunId;
}

id! {
    /// Styles added with [`Pages::insert_style`].
    pub struct StyleId;
}

/// Outcome of a [`Pages::run_script`].
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ScriptResult {
    /// The run.
    pub id: ScriptRunId,
    /// The result as JSON, or why there is none.
    pub outcome: Result<String, Error>,
}

redacted_debug!(ScriptResult);

impl ScriptResult {
    /// Reports an outcome.
    pub fn new(id: ScriptRunId, outcome: Result<String, Error>) -> Self {
        Self { id, outcome }
    }
}

/// A document that is about to be created in a tab or frame. Borrowed from the browser.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Document<'a> {
    /// Full address.
    pub url: &'a str,
    /// Host of [`Self::url`], in lower case.
    pub host: &'a str,
    /// Host of the page in the tab, in lower case. It differs from [`Self::host`] in frames.
    pub page_host: &'a str,
    /// The tab.
    pub tab: TabId,
    /// It is the page itself, not a frame in it.
    pub main_frame: bool,
    /// It belongs to a private window.
    pub private: bool,
    /// MIME type such as `application/json`. All types of XML are `application/xml`.
    pub mime: &'a str,
}

redacted_debug!(Document<'_>);

impl<'a> Document<'a> {
    /// Describes a document. The remaining fields start as an ordinary page and are set directly.
    pub fn new(url: &'a str, host: &'a str, tab: TabId) -> Self {
        Self {
            url,
            host,
            page_host: host,
            tab,
            main_frame: true,
            private: false,
            mime: "text/html",
        }
    }
}

record! {
    /// What a [`DocumentHook`] adds to a document before it is shown.
    #[derive(Default)]
    pub struct Injection {
        ;
        /// CSS. Shared, because the same rules usually go into many documents.
        styles: Vec<Arc<str>>,
        /// JavaScript for the page's own environment, run before the page's scripts.
        scripts: Vec<Arc<str>>,
    }
}

/// Chooses styles and scripts for each document while it is created, for example to hide advertising.
///
/// The browser calls it from several threads and each call delays a page, so the rules for
/// [`RequestFilter`](crate::network::RequestFilter) apply. Only modules built into Meow can use it. External
/// add-ons use [`Pages::add_script`].
pub trait DocumentHook: Send + Sync {
    /// Returns what to add to `document`.
    fn on_document(&self, document: &Document<'_>) -> Injection;
}

record! {
    /// How a [`DocumentViewer`] shows a document.
    ///
    /// The script is the body of a JavaScript function with the parameter `page`. It runs in the document as
    /// soon as that has loaded, and gets everything it needs from there, because the module itself never sees
    /// the content:
    ///
    /// - `text`: the original text, exactly as it arrived.
    /// - `kind` and `address`: the MIME type and the address of the document.
    /// - `body`: the empty body to fill.
    /// - `appearance` and `language`: how Meow looks.
    /// - `search()`: opens the search bar of the browser.
    ///
    /// It returns nothing if the document has to stay as it is, or else an object with these functions:
    ///
    /// - `find(text, step)`: goes to a hit, where `step` is `stay`, `next` or `previous`. Returns `count`,
    ///   `current` from 1 on, and `place` as a rectangle or `null`.
    /// - `stopFinding(isKept)`: removes the marks, and selects the current hit if it is kept.
    /// - `makeRoom(isNeeded)`: the search bar covers the upper right corner now, or no longer.
    /// - `changeAppearance(appearance, language)`: Meow looks different from now on.
    pub struct View {
        /// JavaScript, see above.
        script: Arc<str>,
        ;
        /// CSS that applies only while the document is shown this way.
        style: Arc<str>,
        /// Longer documents stay as they are, in UTF-16 units. Not limited if it is 0.
        longest_text: usize,
    }
}

/// Shows documents in an own way that are nothing but text for the browser, such as JSON.
///
/// The browser asks about every page that is not HTML, also about local files, but only tells the address and
/// the type. Frames, documents with a style of their own, and what the browser cannot show as text stay as they
/// are. Saving the page and showing its source still lead to the original.
///
/// The rules for [`DocumentHook`] apply. Only modules built into Meow can use it, because the script reads files
/// of the user.
pub trait DocumentViewer: Send + Sync {
    /// Returns how to show `document`, or nothing if the browser shall show it.
    fn view(&self, document: &Document<'_>) -> Option<View>;
}

/// Reads and changes web pages. Needs [`Permission::Pages`](crate::Permission::Pages).
///
/// Works only on pages the module has site access to, see [`Manifest::sites`](crate::Manifest::sites).
pub trait Pages {
    /// Adds a script or style for all matching pages from their next load on. Replaces one with the same
    /// name.
    fn add_script(&self, script: PageScript) -> Result<()>;

    /// Removes what [`Pages::add_script`] added. Open pages keep it until they reload.
    fn remove_script(&self, id: &str) -> Result<()>;

    /// Sets or removes the module's document hook.
    fn set_document_hook(&self, hook: Option<Arc<dyn DocumentHook>>) -> Result<()>;

    /// Sets or removes the module's document viewer. Documents that are open stay as they are.
    fn set_document_viewer(&self, viewer: Option<Arc<dyn DocumentViewer>>) -> Result<()> {
        drop(viewer);
        Err(Error::unsupported("a document viewer"))
    }

    /// Runs code once in a tab's page. The result arrives as
    /// [`Event::ScriptFinished`](crate::Event::ScriptFinished).
    fn run_script(&self, tab: TabId, run: ScriptRun) -> Result<ScriptRunId>;

    /// Adds CSS to a tab's page until it navigates.
    fn insert_style(&self, tab: TabId, css: &str) -> Result<StyleId>;

    /// Removes CSS added with [`Pages::insert_style`].
    fn remove_style(&self, tab: TabId, style: StyleId) -> Result<()>;

    /// Sends a JSON value to the module's isolated scripts in a tab.
    fn post_message(&self, tab: TabId, json: &str) -> Result<()>;
}
