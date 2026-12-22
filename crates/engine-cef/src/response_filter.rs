//! Changes the content of responses while they arrive.

use std::{
    fmt::Write,
    sync::{Arc, Mutex, PoisonError},
};

use cef::{
    ImplResponseFilter, ResponseFilter, ResponseFilterStatus, WrapResponseFilter, rc::Rc,
    wrap_response_filter,
};

/// The longest text before the document that is searched for its type.
const MAX_PROLOGUE: usize = 4096;

/// Lets the response fail.
pub(crate) fn discard() -> ResponseFilter {
    Discard::new()
}

/// Adds content security policies to a page. CEF cannot change the headers of a response, but in the
/// page itself a policy has the same effect on everything that follows.
pub(crate) fn add_policies(policies: &[String]) -> Option<ResponseFilter> {
    if policies.is_empty() {
        return None;
    }
    let mut tags = String::new();
    for policy in policies {
        let policy = policy.replace('&', "&amp;").replace('"', "&quot;");
        // Writing into a string cannot fail.
        let _ = write!(
            tags,
            "<meta http-equiv=\"Content-Security-Policy\" content=\"{policy}\">"
        );
    }
    let insertion = Insertion {
        tags: Some(tags),
        waiting: Vec::new(),
    };
    Some(AddTags::new(Arc::new(Mutex::new(insertion))))
}

wrap_response_filter! {
    struct Discard;

    impl ResponseFilter {
        fn init_filter(&self) -> i32 {
            1
        }

        fn filter(
            &self,
            _data_in: Option<&mut Vec<u8>>,
            _data_in_read: Option<&mut usize>,
            _data_out: Option<&mut Vec<u8>>,
            _data_out_written: Option<&mut usize>,
        ) -> ResponseFilterStatus {
            ResponseFilterStatus::ERROR
        }
    }
}

wrap_response_filter! {
    struct AddTags {
        insertion: Arc<Mutex<Insertion>>,
    }

    impl ResponseFilter {
        fn init_filter(&self) -> i32 {
            1
        }

        fn filter(
            &self,
            data_in: Option<&mut Vec<u8>>,
            data_in_read: Option<&mut usize>,
            data_out: Option<&mut Vec<u8>>,
            data_out_written: Option<&mut usize>,
        ) -> ResponseFilterStatus {
            let mut insertion = self.insertion.lock().unwrap_or_else(PoisonError::into_inner);
            let input = data_in.map_or(&[][..], |data| data.as_slice());
            let space = data_out.map_or(&mut [][..], |data| data.as_mut_slice());
            let written = insertion.pass(input, space);
            if let (Some(read), Some(total)) = (data_in_read, data_out_written) {
                *read = input.len();
                *total = written;
            }
            if insertion.waiting.is_empty() {
                ResponseFilterStatus::DONE
            } else {
                ResponseFilterStatus::NEED_MORE_DATA
            }
        }
    }
}

struct Insertion {
    /// None as soon as they are added.
    tags: Option<String>,
    /// What has arrived and does not fit into the output yet.
    waiting: Vec<u8>,
}

impl Insertion {
    /// Takes all of the input, which is empty at the end, and returns how much output there is.
    fn pass(&mut self, input: &[u8], output: &mut [u8]) -> usize {
        self.waiting.extend_from_slice(input);
        if self.tags.is_some() {
            let is_complete = input.is_empty() || self.waiting.len() > MAX_PROLOGUE;
            let Some(position) = prologue(&self.waiting, is_complete) else {
                return 0;
            };
            let tags = self.tags.take().unwrap_or_default();
            self.waiting.splice(position..position, tags.into_bytes());
        }
        let count = self.waiting.len().min(output.len());
        for (target, byte) in output.iter_mut().zip(self.waiting.drain(..count)) {
            *target = byte;
        }
        count
    }
}

/// The length of what has to stay in front: byte order mark, comments and the type of the document,
/// without which the page would be shown like one from the nineties. None if that is not known yet.
fn prologue(page: &[u8], is_complete: bool) -> Option<usize> {
    let mut rest = page.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(page);
    loop {
        rest = rest.trim_ascii_start();
        let end = if rest.starts_with(b"<!--") {
            let end = rest.windows(3).position(|end| end == b"-->");
            end.map(|end| end + 3)
        } else if is_doctype(rest) {
            let end = rest.iter().position(|byte| *byte == b'>');
            return end
                .map(|end| page.len() - rest.len() + end + 1)
                .or(is_complete.then_some(0));
        } else if rest.len() < DOCTYPE.len() {
            None
        } else {
            return Some(page.len() - rest.len());
        };
        match end.and_then(|end| rest.get(end..)) {
            Some(next) => rest = next,
            None if is_complete => return Some(page.len() - rest.len()),
            None => return None,
        }
    }
}

const DOCTYPE: &[u8] = b"<!doctype";

fn is_doctype(text: &[u8]) -> bool {
    let start = text.get(..DOCTYPE.len());
    start.is_some_and(|start| start.eq_ignore_ascii_case(DOCTYPE))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sends the page in pieces of this size.
    fn pass(page: &str, size: usize) -> String {
        let mut insertion = Insertion {
            tags: Some("[tags]".to_owned()),
            waiting: Vec::new(),
        };
        let mut result = Vec::new();
        let mut output = [0; 7];
        for piece in page.as_bytes().chunks(size) {
            let count = insertion.pass(piece, &mut output);
            result.extend_from_slice(&output[..count]);
        }
        loop {
            let count = insertion.pass(&[], &mut output);
            result.extend_from_slice(&output[..count]);
            if insertion.waiting.is_empty() {
                return String::from_utf8(result).unwrap();
            }
        }
    }

    #[test]
    fn policies_follow_the_type_of_the_document() {
        for size in [1, 5, 100] {
            assert_eq!(
                pass("<!DOCTYPE html>\n<p>Hi", size),
                "<!DOCTYPE html>[tags]\n<p>Hi"
            );
            assert_eq!(
                pass("\u{feff}<!-- a > b --> <!doctype html><p>", size),
                "\u{feff}<!-- a > b --> <!doctype html>[tags]<p>"
            );
            assert_eq!(pass("<html><p>Hi", size), "[tags]<html><p>Hi");
            assert_eq!(pass("", size), "[tags]");
        }
    }
}
