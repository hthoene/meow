//! Turns what the user typed into an address.

use std::{env, fmt::Write, net::IpAddr, path::Path};

use url::Url;

/// Schemes that work without `//` or that the user may open on purpose. `javascript:` is missing,
/// because pasted scripts would run inside the current page.
const SCHEMES: [&str; 10] = [
    "about",
    "blob",
    "chrome",
    "chrome-extension",
    "data",
    "file",
    "http",
    "https",
    "meow",
    "view-source",
];

/// The address for an input of the address bar: the input itself, a file, a completed host or a search.
/// None if there is nothing to load. Search terms are appended to `search_address`.
///
/// Hosts get `https`, or `http` if the engine `upgrades` that. Its way also reaches sites without HTTPS.
pub(crate) fn resolve(input: &str, search_address: &str, upgrades: bool) -> Option<String> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if has_known_scheme(input) {
        return Some(input.to_owned());
    }
    if let Some(file) = of_typed_path(input) {
        return Some(file);
    }
    if input.contains(char::is_whitespace) {
        return Some(search(input, search_address));
    }
    let authority = input.split(['/', '?', '#']).next().unwrap_or_default();
    Some(match host_kind(authority) {
        Host::Local => format!("http://{input}"),
        // The engine leaves other ports than the usual one alone.
        Host::Public if upgrades && !authority.contains(':') => format!("http://{input}"),
        Host::Public => format!("https://{input}"),
        Host::None => search(input, search_address),
    })
}

/// Only complete paths are files, because anything else can as well be a website or a search.
fn of_typed_path(input: &str) -> Option<String> {
    let in_home = input.strip_prefix("~/");
    let in_home = in_home.and_then(|path| Some(env::home_dir()?.join(path)));
    of_file(&in_home.unwrap_or_else(|| input.into()))
}

/// The address of the file that an argument of a start in `folder` names, or none if it is something
/// else. A complete path is certain, others count if there is such a file.
pub(crate) fn of_argument(argument: &str, folder: &Path) -> Option<String> {
    if argument.is_empty() || argument.starts_with('-') || argument.contains("://") {
        return None;
    }
    // A complete path replaces the folder.
    let file = folder.join(argument);
    let is_file = Path::new(argument).is_absolute() || file.exists();
    of_file(&file).filter(|_| is_file)
}

/// None if the path is not complete on this system.
fn of_file(path: &Path) -> Option<String> {
    Some(Url::from_file_path(path).ok()?.into())
}

/// The start of an address up to and including the host.
pub(crate) fn site(address: &str) -> &str {
    let end = address.match_indices('/').nth(2).map(|(end, _)| end);
    end.and_then(|end| address.get(..end)).unwrap_or(address)
}

fn has_known_scheme(input: &str) -> bool {
    input.split_once(':').is_some_and(|(scheme, rest)| {
        !rest.is_empty()
            && SCHEMES
                .iter()
                .any(|known| scheme.eq_ignore_ascii_case(known))
    })
}

enum Host {
    /// This computer or an IP address, which rarely have a certificate.
    Local,
    Public,
    None,
}

fn host_kind(authority: &str) -> Host {
    let bracketed = authority
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'));
    let (host, port) = match bracketed {
        Some((host, rest)) => (host, rest.strip_prefix(':')),
        None => match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    if port.is_some_and(|port| port.parse::<u16>().is_err()) {
        return Host::None;
    }
    let is_local = host.eq_ignore_ascii_case("localhost") || host.ends_with(".localhost");
    if is_local || host.parse::<IpAddr>().is_ok() {
        return Host::Local;
    }
    let mut labels = host.rsplit('.');
    let top_level = labels.next().unwrap_or_default();
    let has_domain = labels.next().is_some_and(|label| !label.is_empty());
    let is_name = top_level.chars().count() > 1 && !top_level.chars().all(|c| c.is_ascii_digit());
    let valid = |c: char| c.is_alphanumeric() || matches!(c, '-' | '.' | '_');
    if (has_domain && is_name || port.is_some()) && !host.is_empty() && host.chars().all(valid) {
        return if has_domain {
            Host::Public
        } else {
            Host::Local
        };
    }
    Host::None
}

fn search(terms: &str, search_address: &str) -> String {
    let mut address = String::from(search_address);
    for byte in terms.bytes() {
        match byte {
            b' ' => address.push('+'),
            b'-' | b'.' | b'_' | b'~' => address.push(byte.into()),
            _ if byte.is_ascii_alphanumeric() => address.push(byte.into()),
            // Writing into a string cannot fail.
            _ => drop(write!(address, "%{byte:02X}")),
        }
    }
    address
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::Path};

    use super::{of_argument, resolve};

    fn resolved(input: &str) -> String {
        resolve(input, "https://search.example/?q=", false).unwrap()
    }

    #[test]
    fn complete_addresses_stay_as_they_are() {
        for address in [
            "https://example.org/a b",
            "about:blank",
            "chrome://extensions",
            "HTTP://example.org",
            "view-source:https://example.org",
        ] {
            assert_eq!(resolved(address), address);
        }
    }

    #[test]
    fn a_complete_path_is_a_file() {
        let file = env::temp_dir().join("my page.html");
        let address = resolved(file.to_str().unwrap());
        assert!(address.starts_with("file:///"));
        assert!(address.ends_with("/my%20page.html"));
        assert!(resolved("~/page.html").starts_with("file:///"));
        assert!(!resolved("folder/page").starts_with("file:"));
    }

    #[test]
    fn an_argument_is_a_file_if_there_is_one() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("page.html"), "").unwrap();
        let address = |argument: &str| of_argument(argument, folder.path());
        assert!(address("page.html").unwrap().ends_with("/page.html"));
        let missing = folder.path().join("missing.html");
        assert!(address(missing.to_str().unwrap()).is_some());
        for other in [
            "missing.html",
            "example.org",
            "https://example.org",
            "",
            "-x",
        ] {
            assert_eq!(address(other), None, "{other}");
        }
        assert_eq!(of_argument("page.html", Path::new("")), None);
    }

    #[test]
    fn hosts_get_a_scheme() {
        assert_eq!(resolved(" example.org "), "https://example.org");
        assert_eq!(
            resolved("example.org:8443/a?b"),
            "https://example.org:8443/a?b"
        );
        assert_eq!(resolved("müller.de"), "https://müller.de");
        assert_eq!(resolved("localhost:3000/x"), "http://localhost:3000/x");
        assert_eq!(resolved("nas:8080"), "http://nas:8080");
        assert_eq!(resolved("192.168.0.1"), "http://192.168.0.1");
        assert_eq!(resolved("[::1]:80"), "http://[::1]:80");
    }

    #[test]
    fn the_engine_upgrades_hosts_at_the_usual_port() {
        let resolved = |input| resolve(input, "", true).unwrap();
        assert_eq!(resolved("example.org/a:b"), "http://example.org/a:b");
        assert_eq!(resolved("example.org:8443"), "https://example.org:8443");
    }

    #[test]
    fn everything_else_is_searched() {
        let search = |terms: &str| format!("https://search.example/?q={terms}");
        assert_eq!(resolved("cats"), search("cats"));
        assert_eq!(resolved("what is a.b?"), search("what+is+a.b%3F"));
        assert_eq!(resolved("1.5"), search("1.5"));
        assert_eq!(resolved("note: tea"), search("note%3A+tea"));
        assert_eq!(resolved("größe"), search("gr%C3%B6%C3%9Fe"));
    }

    #[test]
    fn scripts_are_searched_and_never_run() {
        assert!(resolved("javascript:alert(1)").starts_with("https://"));
    }

    #[test]
    fn an_empty_input_loads_nothing() {
        assert_eq!(resolve("  ", "", false), None);
    }
}
