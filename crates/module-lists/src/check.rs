//! Decides whether a download may replace the copy that is in use.

use std::str;

use meow_module_api::network::FetchResponse;
use sha2::{Digest, Sha256};

/// Why a download is not used. The earlier copy stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Rejection {
    #[error("the server answered with status {0}")]
    Status(u16),
    #[error("it is incomplete")]
    Incomplete,
    #[error("it is not a list")]
    NotAList,
    #[error("it lost most of its entries")]
    Shrunk,
    #[error("it is not the expected file")]
    WrongContent,
}

/// The text of a list that has arrived completely.
pub fn check_text(response: &FetchResponse) -> Result<&str, Rejection> {
    check_transfer(response)?;
    let text = str::from_utf8(&response.body).map_err(|_| Rejection::NotAList)?;
    let text = text.trim_start_matches('\u{feff}').trim_start();
    // Hotels and public networks answer every request with their login page.
    if text.starts_with(['<', '{']) {
        return Err(Rejection::NotAList);
    }
    Ok(text)
}

/// Checks the number of entries of a list. `previous` is the one it had before.
pub fn check_entries(count: usize, previous: usize) -> Result<usize, Rejection> {
    if count == 0 {
        return Err(Rejection::NotAList);
    }
    if count * 2 < previous {
        return Err(Rejection::Shrunk);
    }
    Ok(count)
}

/// Checks a file whose content is known.
pub fn check_pinned(response: &FetchResponse, sha256: &str) -> Result<(), Rejection> {
    check_transfer(response)?;
    if hex_digest(&response.body) == sha256 {
        Ok(())
    } else {
        Err(Rejection::WrongContent)
    }
}

pub fn hex_digest(content: &[u8]) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn response(status: u16, body: &str) -> FetchResponse {
        FetchResponse::new(status).body(body)
    }

    #[test]
    fn anything_but_a_complete_text_is_rejected() {
        let list = response(200, "a.example\nb.example");
        let length = |value: &str| vec![("Content-Length".to_owned(), value.to_owned())];

        assert_eq!(check_text(&list), Ok("a.example\nb.example"));
        assert_eq!(
            check_text(&list.clone().headers(length("19"))),
            Ok("a.example\nb.example")
        );
        assert_eq!(
            check_text(&list.headers(length("900"))),
            Err(Rejection::Incomplete)
        );
        assert_eq!(
            check_text(&response(500, "a.example")),
            Err(Rejection::Status(500))
        );
        assert_eq!(
            check_text(&response(200, "<!doctype html>\nLog in")),
            Err(Rejection::NotAList)
        );
    }

    #[test]
    fn a_list_without_or_with_far_fewer_entries_is_rejected() {
        assert_eq!(check_entries(2, 4), Ok(2));
        assert_eq!(check_entries(2, 5), Err(Rejection::Shrunk));
        assert_eq!(check_entries(0, 0), Err(Rejection::NotAList));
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
