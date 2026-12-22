//! Decides whether a download may replace the copy that is in use.

use std::str;

use meow_module_api::network::FetchResponse;
use sha2::{Digest, Sha256};

/// Why a download is not used. The earlier copy stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Rejection {
    #[error("the server answered with status {0}")]
    Status(u16),
    #[error("it is incomplete")]
    Incomplete,
    #[error("it is not a filter list")]
    NotAList,
    #[error("it lost most of its rules")]
    Shrunk,
    #[error("it is not the expected file")]
    WrongContent,
}

/// Checks a filter list and counts its rules. `previous` is the number of rules it had before.
pub(crate) fn check_list(response: &FetchResponse, previous: usize) -> Result<usize, Rejection> {
    check_transfer(response)?;
    let text = str::from_utf8(&response.body).map_err(|_| Rejection::NotAList)?;
    let first = text.trim_start_matches('\u{feff}').trim_start();
    // Hotels and public networks answer every request with their login page.
    if first.starts_with('<') || first.starts_with('{') {
        return Err(Rejection::NotAList);
    }
    let count = rules(text).count();
    if count == 0 {
        return Err(Rejection::NotAList);
    }
    if count * 2 < previous {
        return Err(Rejection::Shrunk);
    }
    Ok(count)
}

/// Checks a file whose content is known.
pub(crate) fn check_pinned(response: &FetchResponse, sha256: &str) -> Result<(), Rejection> {
    check_transfer(response)?;
    if hex_digest(&response.body) == sha256 {
        Ok(())
    } else {
        Err(Rejection::WrongContent)
    }
}

pub(crate) fn hex_digest(content: &[u8]) -> String {
    use std::fmt::Write;

    let mut text = String::with_capacity(64);
    for byte in Sha256::digest(content) {
        // Writing into a string cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

pub(crate) fn header<'a>(response: &'a FetchResponse, name: &str) -> Option<&'a str> {
    let mut headers = response.headers.iter();
    headers
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn check_transfer(response: &FetchResponse) -> Result<(), Rejection> {
    if response.status != 200 {
        return Err(Rejection::Status(response.status));
    }
    // With an encoding the length is the one of the compressed file.
    let encoded = header(response, "content-encoding").is_some_and(|name| name != "identity");
    let expected = header(response, "content-length").and_then(|length| length.parse().ok());
    if !encoded && expected.is_some_and(|expected: usize| expected != response.body.len()) {
        return Err(Rejection::Incomplete);
    }
    Ok(())
}

fn rules(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(['!', '[']))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(status: u16, body: &str) -> FetchResponse {
        FetchResponse::new(status).body(body)
    }

    #[test]
    fn a_list_is_accepted_with_the_number_of_its_rules() {
        let list = response(
            200,
            "[Adblock Plus 2.0]\n! Title: A\n||ads.example^\n\n##.ad\n",
        );

        assert_eq!(check_list(&list, 0), Ok(2));
        assert_eq!(check_list(&list, 4), Ok(2));
    }

    #[test]
    fn anything_but_a_list_is_rejected() {
        let check = |status, body| check_list(&response(status, body), 0);

        assert_eq!(check(500, "||ads.example^"), Err(Rejection::Status(500)));
        assert_eq!(
            check(200, "<!doctype html>\nLog in"),
            Err(Rejection::NotAList)
        );
        assert_eq!(check(200, "! Title: empty\n"), Err(Rejection::NotAList));
        assert_eq!(check(200, ""), Err(Rejection::NotAList));
    }

    #[test]
    fn a_partial_list_is_rejected() {
        let list = response(200, "||a.example^\n||b.exam");
        let length = |value: &str| vec![("Content-Length".to_owned(), value.to_owned())];

        assert_eq!(check_list(&list, 5), Err(Rejection::Shrunk));
        assert_eq!(
            check_list(&list.clone().headers(length("900")), 2),
            Err(Rejection::Incomplete)
        );
        assert_eq!(check_list(&list.headers(length("21")), 2), Ok(2));
    }

    #[test]
    fn a_pinned_file_needs_the_expected_content() {
        let digest = hex_digest(b"content");

        assert_eq!(check_pinned(&response(200, "content"), &digest), Ok(()));
        assert_eq!(
            check_pinned(&response(200, "changed"), &digest),
            Err(Rejection::WrongContent)
        );
    }
}
