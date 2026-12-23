//! Whether others can read or change what a page and its website exchange.

use cef::{
    Browser, CefString, CefStringList, ImplBrowser, ImplBrowserHost, ImplNavigationEntry,
    ImplSslstatus, ImplX509CertPrincipal, ImplX509Certificate, SslContentStatus, Sslstatus,
    X509CertPrincipal,
};
use meow_core::{Certificate, Connection, TabChange, TabEvent, TabId};

use crate::state::State;

/// Between 1601, where Chromium begins to count, and 1970.
const MICROSECONDS_BEFORE_1970: i64 = 11_644_473_600_000_000;

/// None if nothing arrived from a website.
fn describe(browser: &Browser) -> Option<Connection> {
    let entry = browser.host()?.visible_navigation_entry()?;
    let address = CefString::from(&entry.url()).to_string();
    if address.starts_with("http://") {
        return Some(Connection::Insecure);
    }
    let status = entry
        .sslstatus()
        .filter(|_| address.starts_with("https://"))?;
    status.x509_certificate()?;
    Some(if is_secure(&status) {
        Connection::Secure
    } else {
        Connection::Insecure
    })
}

fn is_secure(status: &Sslstatus) -> bool {
    // Chromium takes everything outside these bits for errors. The number has a sign on Windows only,
    // so its type stays open here.
    let has_errors = status.cert_status().get_raw() & !0x00ff_0000 != 0;
    !has_errors && status.content_status() == SslContentStatus::NORMAL_CONTENT
}

fn subject_name(principal: &X509CertPrincipal) -> String {
    CefString::from(&principal.common_name()).to_string()
}

/// With the organisation, because the names of authorities are often as short as `R12`.
fn issuer_name(principal: &X509CertPrincipal) -> String {
    let mut organisations = CefStringList::new();
    principal.organization_names(Some(&mut organisations));
    let organisation = organisations.into_iter().next().unwrap_or_default();
    let name = subject_name(principal);
    if organisation.is_empty() || name.contains(&organisation) {
        name
    } else if name.is_empty() {
        organisation
    } else {
        format!("{organisation} ({name})")
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a number holds milliseconds for many thousand years"
)]
fn milliseconds_since_1970(time: i64) -> f64 {
    ((time - MICROSECONDS_BEFORE_1970) / 1000) as f64
}

impl State {
    pub(crate) fn report_connection(&self, tab: TabId) {
        if let Some(browser) = self.tab_browser(tab) {
            let change = TabChange::Connection(describe(&browser));
            self.emit_for_tab(tab, TabEvent::Changed(change));
        }
    }

    pub(crate) fn certificate(&self, tab: TabId) -> Option<Certificate> {
        let entry = self.tab_browser(tab)?.host()?.visible_navigation_entry()?;
        let certificate = entry.sslstatus()?.x509_certificate()?;
        let subject = certificate.subject();
        let issuer = certificate.issuer();
        Some(Certificate {
            issued_to: subject.as_ref().map_or_default(subject_name),
            issued_by: issuer.as_ref().map_or_default(issuer_name),
            valid_until: milliseconds_since_1970(certificate.valid_expiry().val),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_of_chromium_become_those_of_the_interface() {
        let day = 86_400_000_000;
        let time = milliseconds_since_1970(MICROSECONDS_BEFORE_1970 + day);
        assert!((time - 86_400_000.0).abs() < f64::EPSILON);
    }
}
