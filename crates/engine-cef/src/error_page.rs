//! Puts a page of Meow where Chromium would tell about an error or an unsafe connection.
//!
//! Only the content changes. The document stays the one of Chromium, so its address, the history, loading
//! again and the exceptions for unsafe websites work as usual, and no website can open it. Whatever Meow has
//! no page for, such as the warning of Safe Browsing, keeps the content of Chromium.

use cef::{
    CefString, ImplBrowser, ImplFrame, ImplListValue, ImplProcessMessage, ImplV8Context,
    ImplV8Handler, ImplV8Value, ProcessId, ProcessMessage, V8Context, V8Handler, V8Value,
    WrapV8Handler, process_message_create, rc::Rc, v8_context_get_current_context,
    v8_value_create_bool, v8_value_create_function, wrap_v8_handler,
};
use meow_core::{CertificateFlaw, PageFailure, PageProblem, TabChange, TabEvent, TabId};
use serde_json::Value;

use crate::{
    canvas,
    crash::{self, Crash},
    icon,
    state::State,
    tab::Tab,
};

const ADDRESS: &str = "chrome-error://chromewebdata/";
const FAILED: &str = "page-failed";
const LEFT: &str = "error-page-left";
const RELOADED: &str = "error-page-reloaded";
const SCRIPT: &str = "error-page.js";
const STYLE: &str = "error-page.css";
const FONT: &str = "MonaSans.woff2";

/// Hides the content of Chromium until that of Meow arrives. Its scripts begin with the same event, so
/// they never run if Meow has a page. While Chromium still looks for the cause, it corrects itself.
const PREPARE: &str = r"
((report, leave, reload) => {
  const cover = new CSSStyleSheet();
  cover.replaceSync(':root { background: none !important } body { display: none !important }');
  document.adoptedStyleSheets = [cover];
  const tell = (facts) => report(
    String(facts?.type ?? ''),
    String(facts?.errorCode ?? ''),
    facts?.overridable === true,
    facts?.bad_clock === true,
    document.title,
  );
  document.addEventListener('DOMContentLoaded', (event) => {
    if (!tell(globalThis.loadTimeDataRaw)) {
      document.adoptedStyleSheets = [];
      return;
    }
    event.stopImmediatePropagation();
    globalThis.updateForDnsProbe = tell;
    globalThis.leaveErrorPage = leave;
    globalThis.reloadErrorPage = reload;
  }, { once: true });
})";

/// Whether a document shows an error. This is how the process that shows it sees the address.
pub(crate) fn is_error(address: &str) -> bool {
    address == ADDRESS
}

/// Takes over a new document with an error before anything of it is visible.
pub(crate) fn prepare(context: &V8Context) {
    let mut prepare = None;
    context.eval(
        Some(&CefString::from(PREPARE)),
        None,
        0,
        Some(&mut prepare),
        Some(&mut None),
    );
    let function = |name: &'static str| {
        v8_value_create_function(Some(&CefString::from(name)), Some(&mut Report::new(name)))
    };
    if let Some(prepare) = prepare {
        let functions = [FAILED, LEFT, RELOADED].map(function);
        prepare.execute_function(None, Some(&functions));
    }
}

/// What Chromium's document says about itself.
struct Facts {
    kind: String,
    code: String,
    can_continue: bool,
    has_wrong_time: bool,
    title: String,
}

impl Facts {
    /// None if Meow has no page for it.
    fn problem(&self) -> Option<PageProblem> {
        let code = self.code();
        Some(match &*self.kind {
            "" if code.is_empty() => return None,
            "" => load_problem(code),
            "SSL" => PageProblem::Certificate {
                flaw: self.flaw(),
                can_continue: self.can_continue,
            },
            "HTTPS_ONLY" => PageProblem::Unencrypted,
            "INSECURE_FORM" => PageProblem::UnencryptedForm,
            _ => return None,
        })
    }

    fn code(&self) -> &str {
        self.code.strip_prefix("net::").unwrap_or(&self.code)
    }

    fn flaw(&self) -> CertificateFlaw {
        match self.code() {
            code if self.has_wrong_time || code == "ERR_CERT_DATE_INVALID" => {
                CertificateFlaw::WrongTime
            }
            "ERR_CERT_COMMON_NAME_INVALID" => CertificateFlaw::OtherWebsite,
            "ERR_CERT_AUTHORITY_INVALID" => CertificateFlaw::UnknownIssuer,
            "ERR_CERT_REVOKED" => CertificateFlaw::Revoked,
            _ => CertificateFlaw::Unknown,
        }
    }
}

fn load_problem(code: &str) -> PageProblem {
    if let Some(status) = code.strip_prefix("HTTP ERROR ") {
        return status
            .parse()
            .map_or(PageProblem::Unknown, |status| PageProblem::Status {
                status,
            });
    }
    match code {
        "ERR_INTERNET_DISCONNECTED" | "DNS_PROBE_FINISHED_NO_INTERNET" => PageProblem::Offline,
        "ERR_NAME_NOT_RESOLVED" => PageProblem::NotFound,
        "ERR_CONNECTION_REFUSED"
        | "ERR_CONNECTION_RESET"
        | "ERR_CONNECTION_CLOSED"
        | "ERR_CONNECTION_ABORTED"
        | "ERR_CONNECTION_FAILED"
        | "ERR_CONNECTION_TIMED_OUT"
        | "ERR_TIMED_OUT"
        | "ERR_ADDRESS_UNREACHABLE"
        | "ERR_EMPTY_RESPONSE" => PageProblem::NoAnswer,
        "ERR_TOO_MANY_REDIRECTS" => PageProblem::Redirects,
        "ERR_BLOCKED_BY_CLIENT" => PageProblem::Blocked,
        "ERR_FILE_NOT_FOUND" => PageProblem::NoFile,
        "ERR_CACHE_MISS" => PageProblem::Resend,
        _ if code.starts_with("DNS_PROBE_") => PageProblem::NotFound,
        _ if code.starts_with("ERR_SSL_") => PageProblem::Encryption,
        _ if code.starts_with("ERR_PROXY_") || code.starts_with("ERR_TUNNEL_") => {
            PageProblem::Proxy
        }
        _ => PageProblem::Unknown,
    }
}

wrap_v8_handler! {
    struct Report {
        name: &'static str,
    }

    impl V8Handler {
        fn execute(
            &self,
            _name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            arguments: Option<&[Option<V8Value>]>,
            result: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            let Some(context) = v8_context_get_current_context() else {
                return 0;
            };
            let mut message = process_message_create(Some(&CefString::from(self.name)));
            let list = message.as_ref().and_then(ImplProcessMessage::argument_list);
            let (Some(frame), Some(list)) = (context.frame(), list) else {
                return 0;
            };
            for (index, value) in (0..).zip(arguments.unwrap_or_default().iter().flatten()) {
                if value.is_bool() != 0 {
                    list.set_bool(index, value.bool_value());
                } else {
                    list.set_string(index, Some(&CefString::from(&value.string_value())));
                }
            }
            let is_known = self.name != FAILED || facts(&list).problem().is_some();
            if !is_known {
                canvas::watch(&context);
            }
            if let Some(result) = result {
                *result = v8_value_create_bool(is_known.into());
            }
            frame.send_process_message(ProcessId::BROWSER, message.as_mut());
            1
        }
    }
}

fn facts(list: &cef::ListValue) -> Facts {
    let text = |index| CefString::from(&list.string(index)).to_string();
    Facts {
        kind: text(0),
        code: text(1),
        can_continue: list.bool(2) != 0,
        has_wrong_time: list.bool(3) != 0,
        title: text(4),
    }
}

impl State {
    /// Returns whether the message was about this. A hijacked page could send it as well, but would only
    /// change what itself looks like.
    pub(crate) fn receive_from_error_page(
        &self,
        tab: Option<TabId>,
        message: Option<&ProcessMessage>,
    ) -> bool {
        let Some(message) = message else { return false };
        let name = CefString::from(&message.name()).to_string();
        let event = match (&*name, message.argument_list()) {
            (FAILED, Some(list)) => tab.and_then(|tab| self.describe_failure(tab, &facts(&list))),
            (LEFT, _) => Some(TabEvent::ErrorPageLeft),
            (RELOADED, _) => {
                // The document itself may not open pages of Meow or files.
                if let Some(browser) = tab.and_then(|tab| self.tab_browser(tab)) {
                    browser.reload();
                }
                None
            }
            _ => return false,
        };
        if let (Some(tab), Some(event)) = (tab, event) {
            self.emit_for_tab(tab, event);
        }
        true
    }

    fn describe_failure(&self, tab: TabId, facts: &Facts) -> Option<TabEvent> {
        let (crash, title) = self.with_tab(tab, |tab| {
            tab.has_new_error = false;
            (tab.crash.take(), tab.title.clone())
        })?;
        if let Some(Crash { problem, code }) = crash {
            crash::finish(tab);
            return Some(TabEvent::PageFailed(PageFailure {
                problem,
                code,
                title,
            }));
        }
        let Some(mut problem) = facts.problem() else {
            return Some(TabEvent::Changed(TabChange::Title(facts.title.clone())));
        };
        if let PageProblem::Certificate { flaw, .. } = &mut problem
            && *flaw == CertificateFlaw::WrongTime
            && !facts.has_wrong_time
            && let Some(certificate) = self.certificate(tab)
            && certificate.valid_until < milliseconds_now()
        {
            *flaw = CertificateFlaw::Expired {
                since: certificate.valid_until,
            };
        }
        Some(TabEvent::PageFailed(PageFailure {
            problem,
            code: facts.code().to_owned(),
            title: String::new(),
        }))
    }

    /// An error is about to take the place of the page.
    pub(crate) fn expect_error(&self, tab: TabId) {
        self.with_tab(tab, |tab| tab.has_new_error = true);
        // The page of Meow has the same colour.
        self.set_canvas(tab, canvas::Canvas::Theme);
    }

    /// Whether the tab shows a document with an error whose content is not decided yet.
    pub(crate) fn has_new_error(&self, tab: TabId) -> bool {
        self.with_tab(tab, |tab| tab.has_new_error) == Some(true)
    }

    /// Fills the document with an error, unless something else is there by now.
    pub(crate) fn show_error_page(&self, tab: TabId, page: &str) {
        let file = |name| {
            let mut files = self.interface_files.iter();
            files
                .find(|(known, _)| *known == name)
                .map(|(_, file)| *file)
        };
        let text = |name| file(name).and_then(|file| str::from_utf8(file).ok());
        let frame = self.tab_browser(tab).and_then(|tab| tab.main_frame());
        let (Some(frame), Some(script), Some(style)) = (frame, text(SCRIPT), text(STYLE)) else {
            return;
        };
        // The document may not load any files.
        let font = icon::data_address("font/woff2", file(FONT).unwrap_or_default());
        let style = Value::from(style.replace(&format!("./{FONT}"), &font));
        let script = format!(
            "if (location.href === '{ADDRESS}') {{ {script}\nerrorPage.show({page}, {style}); }}"
        );
        frame.execute_java_script(Some(&CefString::from(&*script)), None, 0);
    }

    pub(crate) fn with_tab<T>(&self, id: TabId, action: impl FnOnce(&mut Tab) -> T) -> Option<T> {
        let mut tabs = self.tabs.borrow_mut();
        tabs.iter_mut().find(|tab| tab.id == id).map(action)
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a number holds milliseconds for many thousand years"
)]
fn milliseconds_now() -> f64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0.0, |now| now.as_millis() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(kind: &str, code: &str) -> Option<PageProblem> {
        let facts = Facts {
            kind: kind.to_owned(),
            code: code.to_owned(),
            can_continue: false,
            has_wrong_time: false,
            title: String::new(),
        };
        facts.problem()
    }

    #[test]
    fn only_known_pages_are_replaced() {
        assert_eq!(problem("SAFEBROWSING", ""), None);
        assert_eq!(problem("CAPTIVE_PORTAL", ""), None);
        assert_eq!(problem("", ""), None);
        assert_eq!(problem("HTTPS_ONLY", ""), Some(PageProblem::Unencrypted));
        let flaw = CertificateFlaw::UnknownIssuer;
        let can_continue = false;
        assert_eq!(
            problem("SSL", "net::ERR_CERT_AUTHORITY_INVALID"),
            Some(PageProblem::Certificate { flaw, can_continue })
        );
    }

    #[test]
    fn errors_are_explained_by_their_name() {
        for (code, expected) in [
            ("DNS_PROBE_FINISHED_NXDOMAIN", PageProblem::NotFound),
            ("DNS_PROBE_FINISHED_NO_INTERNET", PageProblem::Offline),
            ("ERR_SSL_PROTOCOL_ERROR", PageProblem::Encryption),
            ("HTTP ERROR 503", PageProblem::Status { status: 503 }),
            ("ERR_SOMETHING_NEW", PageProblem::Unknown),
        ] {
            assert_eq!(problem("", code), Some(expected), "{code}");
        }
    }
}
