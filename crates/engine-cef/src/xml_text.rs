//! Lets a page keep the original text of an XML document.
//!
//! Chromium only keeps the elements it reads from one, and builds a second tree to show them, which takes
//! seconds for a few megabytes. For documents that a module shows, the text therefore arrives inside of a tiny
//! page. Chromium still finds out about the encoding by itself. Whatever else asks for the document gets it
//! unchanged, such as saving it or the page with its source.

mod head;

use std::sync::{Arc, Mutex, PoisonError};

use cef::{
    Browser, CefString, ImplBrowser, ImplBrowserHost, ImplNavigationEntry, ImplResponse,
    ImplResponseFilter, Response, ResponseFilter, ResponseFilterStatus, WrapResponseFilter, rc::Rc,
    wrap_response_filter,
};
use meow_core::{WebHooks, host_of};
use meow_module_api::{pages::Document, tabs::TabId};

use self::head::{HTML, Width, ascii, encoding, is_data, width_of};
use crate::{client::Role, hooks::Hooks};

/// The attribute by which the page knows that it is such a text.
pub(crate) const MARK: &str = "data-meow-text";

/// The longest beginning that is searched for a style.
const LONGEST_HEAD: usize = 64 << 10;
const BREAK: &str = "]]><![CDATA[";
/// More than one byte of the original text can turn into, together with what is around it.
const LONGEST_BYTE: usize = 48;
const END: &str = "]]></pre></body></html>";

/// Remembers whether a tab is about to show the source of a page, for which nothing may change.
pub(crate) fn note_source(hooks: &Hooks, role: Role, browser: &Browser) {
    let has_viewer = hooks.get().is_some_and(WebHooks::has_viewer);
    if let (Role::Tab(tab), true) = (role, has_viewer) {
        // Chromium removes this part from all other addresses.
        let entry = browser
            .host()
            .and_then(|host| host.visible_navigation_entry());
        let address = entry.map(|entry| CefString::from(&entry.display_url()).to_string());
        let is_source = address.is_some_and(|address| address.starts_with("view-source:"));
        hooks.set_source_tab(tab, is_source);
    }
}

/// The filter for the page in a tab, or none if no module wants to show it.
pub(crate) fn filter(
    hooks: &Hooks,
    tab: TabId,
    address: &str,
    response: &Response,
) -> Option<ResponseFilter> {
    let mime = CefString::from(&response.mime_type()).to_string();
    // Chromium turns feeds from the web into plain text.
    let is_feed = ["application/rss+xml", "application/atom+xml"].contains(&&*mime);
    let is_xml = ["text/xml", "application/xml"].contains(&&*mime)
        || (is_feed && address.starts_with("file:"));
    if !is_xml || is_download(response) || hooks.is_source_tab(tab) {
        return None;
    }
    let mut document = Document::new(address, host_of(address), tab);
    document.mime = "application/xml";
    hooks.get()?.view(&document)?;
    Some(Wrap::new(Arc::default()))
}

/// Whether the website wants the document to be saved, which has to be the original.
fn is_download(response: &Response) -> bool {
    let name = CefString::from("content-disposition");
    let disposition = CefString::from(&response.header_by_name(Some(&name))).to_string();
    let kind = disposition.split(';').next().unwrap_or_default().trim();
    !kind.is_empty() && !kind.eq_ignore_ascii_case("inline")
}

wrap_response_filter! {
    struct Wrap {
        text: Arc<Mutex<Text>>,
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
            let mut text = self.text.lock().unwrap_or_else(PoisonError::into_inner);
            let input = data_in.map_or(&[][..], |data| data.as_slice());
            let space = data_out.map_or(&mut [][..], |data| data.as_mut_slice());
            let (read, written) = text.pass(input, space);
            if let (Some(total_read), Some(total_written)) = (data_in_read, data_out_written) {
                *total_read = read;
                *total_written = written;
            }
            if text.is_waiting() {
                ResponseFilterStatus::NEED_MORE_DATA
            } else {
                ResponseFilterStatus::DONE
            }
        }
    }
}

#[derive(Default)]
struct Text {
    step: Step,
    /// How the characters are stored.
    width: Width,
    /// What has arrived, but cannot be passed on yet: the beginning, or half of a character.
    head: Vec<u8>,
    /// What does not fit into the output yet.
    waiting: Vec<u8>,
    /// How many closing brackets came last.
    brackets: usize,
}

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Step {
    /// It is not known yet whether the text stays as it is.
    #[default]
    Head,
    Unchanged,
    Wrapped,
    Ended,
}

impl Text {
    /// Whether CEF has to come back, also after the last part of the original text.
    fn is_waiting(&self) -> bool {
        matches!(self.step, Step::Head | Step::Wrapped) || !self.waiting.is_empty()
    }

    /// Returns how much of the input it took and how much output there is. The input is empty at the end.
    ///
    /// CEF calls again at once as long as something of the input is left, but not if only output is. So all of
    /// the input is only taken once everything fits.
    fn pass(&mut self, input: &[u8], output: &mut [u8]) -> (usize, usize) {
        let mut read = 0;
        if self.waiting.is_empty() {
            if self.step == Step::Head {
                read = self.begin(input);
                if self.step != Step::Head {
                    let head = std::mem::take(&mut self.head);
                    self.push(&head);
                }
            } else if let Some((last, others)) = input
                .get(..input.len().min(output.len()))
                .unwrap_or_default()
                .split_last()
            {
                self.push(others);
                read = others.len();
                if self.waiting.len() + LONGEST_BYTE <= output.len() {
                    self.push(&[*last]);
                    read += 1;
                }
            }
            if input.is_empty() && self.step == Step::Wrapped {
                self.write(END);
                self.step = Step::Ended;
            }
        }
        let count = self.waiting.len().min(output.len());
        for (target, byte) in output.iter_mut().zip(self.waiting.drain(..count)) {
            *target = byte;
        }
        (read, count)
    }

    /// Collects the beginning until it tells what to do. Returns how much of the input belongs to it.
    fn begin(&mut self, input: &[u8]) -> usize {
        self.head.extend_from_slice(input);
        let is_complete = input.is_empty() || self.head.len() > LONGEST_HEAD;
        let (mark, width) = width_of(&self.head);
        let text = ascii(self.head.get(mark.len()..).unwrap_or_default(), width);
        match is_data(&text) {
            None if !is_complete => return input.len(),
            Some(false) => self.step = Step::Unchanged,
            _ => {
                self.step = Step::Wrapped;
                self.width = width;
                self.waiting.extend_from_slice(mark);
                self.head.drain(..mark.len());
                self.write(&opening(encoding(&text)));
            }
        }
        // The last byte stays, so that CEF comes back for the output.
        let kept = usize::from(!input.is_empty());
        self.head.truncate(self.head.len() - kept);
        input.len() - kept
    }

    /// Passes a part of the original text on.
    fn push(&mut self, part: &[u8]) {
        if self.step == Step::Unchanged {
            self.waiting.extend_from_slice(part);
            return;
        }
        let size = if self.width == Width::One { 1 } else { 2 };
        let part = [std::mem::take(&mut self.head).as_slice(), part].concat();
        let characters = part.chunks_exact(size);
        self.head = characters.remainder().to_vec();
        for character in characters {
            match self.width.ascii(character) {
                b'>' if self.brackets >= 2 => {
                    self.write(BREAK);
                    self.waiting.extend_from_slice(character);
                    self.brackets = 0;
                }
                // XML cannot contain them in any way.
                0..=8 | 11 | 12 | 14..=31 => {
                    self.write("]]>&#xFFFD;<![CDATA[");
                    self.brackets = 0;
                }
                code => {
                    self.waiting.extend_from_slice(character);
                    self.brackets = if code == b']' { self.brackets + 1 } else { 0 };
                }
            }
        }
    }

    fn write(&mut self, text: &str) {
        for byte in text.bytes() {
            match self.width {
                Width::One => self.waiting.push(byte),
                Width::TwoLittle => self.waiting.extend_from_slice(&[byte, 0]),
                Width::TwoBig => self.waiting.extend_from_slice(&[0, byte]),
            }
        }
    }
}

fn opening(encoding: Option<&str>) -> String {
    let declaration = encoding
        .map_or_default(|encoding| format!("<?xml version=\"1.0\" encoding=\"{encoding}\"?>"));
    format!("{declaration}<html xmlns=\"{HTML}\" {MARK}=\"\"><body><pre><![CDATA[")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sends the document in pieces of this size, the way CEF does.
    fn pass(document: &[u8], size: usize) -> Vec<u8> {
        let mut text = Text::default();
        let mut result = Vec::new();
        let mut output = [0; 60];
        for piece in document.chunks(size) {
            let mut rest = piece;
            while !rest.is_empty() {
                let (read, count) = text.pass(rest, &mut output);
                result.extend_from_slice(&output[..count]);
                rest = &rest[read..];
            }
            assert!(text.waiting.is_empty());
        }
        loop {
            let (_, count) = text.pass(&[], &mut output);
            result.extend_from_slice(&output[..count]);
            if !text.is_waiting() {
                return result;
            }
        }
    }

    fn wrapped(declaration: &str, text: &str) -> String {
        format!(
            "{declaration}<html xmlns=\"http://www.w3.org/1999/xhtml\" data-meow-text=\"\"><body><pre>\
             <![CDATA[{text}]]></pre></body></html>"
        )
    }

    #[test]
    fn the_text_arrives_inside_of_a_page() {
        for size in [1, 5, 1000] {
            let pass = |text: &str| String::from_utf8(pass(text.as_bytes(), size)).unwrap();
            assert_eq!(pass("<a>1</a>"), wrapped("", "<a>1</a>"));
            assert_eq!(pass(""), wrapped("", ""));
            assert_eq!(pass("oops"), wrapped("", "oops"));
            let text = "<?xml version='1.0' encoding='ISO-8859-1'?>\n<!-- a > b --><a/>";
            let declaration = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>";
            assert_eq!(pass(text), wrapped(declaration, text));
            assert_eq!(
                pass("\u{feff}<a/>"),
                format!("\u{feff}{}", wrapped("", "<a/>"))
            );
            assert_eq!(
                pass("<a><![CDATA[]]]]>\u{1}</a>"),
                wrapped("", "<a><![CDATA[]]]]]]><![CDATA[>]]>&#xFFFD;<![CDATA[</a>")
            );
        }
    }

    #[test]
    fn two_bytes_per_character_stay_two() {
        let utf16 =
            |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
        for size in [1, 3, 1000] {
            let result = pass(&utf16("\u{feff}<ä>]]></ä>"), size);
            let expected = format!("\u{feff}{}", wrapped("", "<ä>]]]]><![CDATA[></ä>"));
            assert_eq!(result, utf16(&expected));
        }
    }

    #[test]
    fn documents_with_a_style_stay_as_they_are() {
        for text in [
            "<?xml version=\"1.0\"?><?xml-stylesheet href=\"a.xsl\"?><a/>",
            "<html xmlns=\"http://www.w3.org/1999/xhtml\"><p/></html>",
            "<!DOCTYPE svg [<!ENTITY a \"b\">]><s:svg id='1' xmlns:s='http://www.w3.org/2000/svg'/>",
        ] {
            for size in [1, 1000] {
                assert_eq!(pass(text.as_bytes(), size), text.as_bytes());
            }
        }
    }
}
