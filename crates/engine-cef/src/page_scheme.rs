//! The channel between web pages and the modules.
//!
//! Pages reach Meow through an own scheme that the content security policy of a page does not apply
//! to. A page could call it as well, but all it gets is what applies to itself anyway.
//!
//! - `meow-page://document/<type>?<address>` returns what belongs into a document before it is shown. The
//!   type is empty for HTML.
//! - `meow-page://message/<module>` takes a message of an isolated script.

use std::{borrow::Cow, sync::Arc};

use cef::{
    CefString, Frame, ImplFrame, ImplPostData, ImplPostDataElement, ImplRequest, Request,
    sys::cef_scheme_options_t,
};
use meow_core::{Additions, EngineEvent, TabEvent, WebHooks, host_of};
use meow_module_api::{
    pages::{Document, Resource},
    tabs::TabId,
    ui::PageMessage,
};
use serde_json::json;

use crate::{
    client::Role,
    document_view,
    hooks::Hooks,
    page_code,
    state::{Job, post},
};

pub(crate) const SCHEME: &str = "meow-page";
const DOCUMENT: &str = "meow-page://document/";
const MESSAGE: &str = "meow-page://message/";

pub(crate) const SCHEME_OPTIONS: i32 = cef_scheme_options_t::CEF_SCHEME_OPTION_STANDARD as i32
    | cef_scheme_options_t::CEF_SCHEME_OPTION_SECURE as i32
    | cef_scheme_options_t::CEF_SCHEME_OPTION_CORS_ENABLED as i32
    | cef_scheme_options_t::CEF_SCHEME_OPTION_CSP_BYPASSING as i32
    | cef_scheme_options_t::CEF_SCHEME_OPTION_FETCH_ENABLED as i32;

pub(crate) fn is_own_address(address: &str) -> bool {
    address.starts_with("meow-page:")
}

/// Handles a request and returns the answer. `origin` is where it comes from according to Chromium.
pub(crate) fn answer(
    hooks: &Hooks,
    role: Role,
    frame: Option<&Frame>,
    request: &Request,
    address: &str,
    origin: &str,
) -> Option<Arc<Resource>> {
    let (Role::Tab(tab), Some(frame)) = (role, frame) else {
        return None;
    };
    let page = TabId::from_raw(tab.0.into());
    let is_from = |document: &str| host_of(document) == host_of(origin);
    let body = if let Some(question) = address.strip_prefix(DOCUMENT) {
        let (mime, document) = question.split_once('?')?;
        // Local files have no host, and no website may ask about them.
        let is_file = document.starts_with("file:");
        if origin == "null" || is_from(document) && is_file == origin.starts_with("file:") {
            additions(hooks, page, frame, (mime, document))
        } else {
            Vec::new()
        }
    } else {
        let module = address.strip_prefix(MESSAGE)?.to_owned();
        let body = body(request);
        let (document, json) = body.split_once('\n')?;
        if is_from(document) {
            let message = PageMessage::new(page, document, json).main_frame(frame.is_main() != 0);
            // The UI thread knows by now that this page has replaced the previous one.
            post(Job::Emit(Arc::new(move || EngineEvent::Tab {
                tab,
                event: TabEvent::PageMessage {
                    module: module.clone(),
                    message: message.clone(),
                },
            })));
        }
        Vec::new()
    };
    Some(Arc::new(Resource::new("application/json", body)))
}

/// Styles, scripts and the view for a document, or nothing at all.
fn additions(hooks: &Hooks, tab: TabId, frame: &Frame, (mime, address): (&str, &str)) -> Vec<u8> {
    let changes = |hooks: &&WebHooks| hooks.changes_documents() || hooks.has_viewer();
    let Some(hooks) = hooks.get().filter(changes) else {
        return Vec::new();
    };
    let host = host_of(address);
    let mut document = Document::new(address, host, tab);
    document.main_frame = frame.is_main() != 0;
    let page = main_frame_address(frame);
    if !document.main_frame {
        document.page_host = host_of(&page);
    }
    // Modules and add-ons have access to websites. That does not include the files of the user.
    let additions = if address.starts_with("file:") {
        Additions::default()
    } else {
        hooks.on_document(&document)
    };
    let view = (!mime.is_empty() && document.main_frame).then(|| {
        document.mime = mime;
        hooks.view(&document)
    });
    let view = view.flatten().map(|view| document_view::describe(&view));
    if additions.styles.is_empty() && additions.scripts.is_empty() && view.is_none() {
        return Vec::new();
    }
    let scripts = additions.scripts.iter();
    let scripts: Vec<Cow<'_, str>> = scripts
        .map(|(script, run_at)| page_code::scheduled(script, *run_at))
        .collect();
    let styles: Vec<&str> = additions.styles.iter().map(|style| &**style).collect();
    json!({ "styles": styles, "scripts": scripts, "view": view })
        .to_string()
        .into_bytes()
}

pub(crate) fn main_frame_address(frame: &Frame) -> String {
    let mut current = frame.clone();
    while let Some(parent) = current.parent() {
        current = parent;
    }
    CefString::from(&current.url()).to_string()
}

fn body(request: &Request) -> String {
    let Some(data) = request.post_data() else {
        return String::new();
    };
    let mut elements = vec![None; data.element_count()];
    data.elements(Some(&mut elements));
    let mut body = Vec::new();
    for element in elements.into_iter().flatten() {
        let mut part = vec![0; element.bytes_count()];
        let size = element.bytes(part.len(), part.as_mut_ptr());
        part.truncate(size);
        body.append(&mut part);
    }
    String::from_utf8(body).unwrap_or_default()
}
