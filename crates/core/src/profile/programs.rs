//! Links to other programs, for example to write a mail. A website never reaches one without a question.

use std::{
    fmt::Write,
    sync::mpsc::{Receiver, Sender, channel},
};

use meow_ui_protocol::{PageAddress, QuestionTopic, TabId, WebsiteName};

use super::{Profile, questions::Asker};
use crate::{engine::Engine, website::website_name};

/// Never leave the browser. Behind them are files, scripts and parts of the system that websites must not
/// reach, not even with a careless click. Chrome refuses most of them as well.
const FORBIDDEN: [&str; 25] = [
    "about",
    "afp",
    "blob",
    "chrome",
    "data",
    "disk",
    "disks",
    "file",
    "hcp",
    "ie.http",
    "javascript",
    "meow",
    "mk",
    "ms-cxh",
    "ms-cxh-full",
    "ms-help",
    "ms-msdt",
    "ms-officecmd",
    "nntp",
    "res",
    "search",
    "search-ms",
    "shell",
    "vbscript",
    "vnd.ms.radio",
];

/// What the system answers when Meow looks for programs.
pub(super) struct FoundPrograms {
    answers: (Sender<Answer>, Receiver<Answer>),
    last_question: u32,
}

struct Answer {
    tab: TabId,
    number: u32,
    website: Option<WebsiteName>,
    around: Option<WebsiteName>,
    topic: QuestionTopic,
}

impl Default for FoundPrograms {
    fn default() -> Self {
        Self {
            answers: channel(),
            last_question: 0,
        }
    }
}

impl<E: Engine> Profile<E> {
    /// Looks for the program and then asks the user. A page can do that once on its own, otherwise it
    /// could ask until the user gives in.
    pub(super) fn ask_for_program(
        &mut self,
        id: TabId,
        address: String,
        page: &str,
        is_clicked: bool,
    ) {
        let Some(scheme) = scheme(&address) else {
            return;
        };
        let number = self.found_programs.last_question.wrapping_add(1);
        let Some(tab) = self.tab_mut(id) else { return };
        if tab.program_question.is_some() && !is_clicked {
            return;
        }
        tab.program_question = Some(number);
        // A new tab has no page yet if its address leads to another program at once.
        let website = website_name(page).or_else(|| website_name(tab.route.last()?));
        let around = website_name(&tab.shown.url);
        self.found_programs.last_question = number;
        let answers = self.found_programs.answers.0.clone();
        let wake = self.engine().waker(self.id());
        let report = Box::new(move |program| {
            let address = PageAddress(address);
            let topic = QuestionTopic::Program { program, address };
            // The profile may have closed.
            let _ = answers.send(Answer {
                tab: id,
                number,
                website,
                around,
                topic,
            });
            wake();
        });
        self.shared.environment.programs.find(scheme, report);
    }

    /// The page may be gone by now, or the user clicked on something else.
    pub(super) fn show_found_programs(&mut self) {
        let answers: Vec<_> = self.found_programs.answers.1.try_iter().collect();
        for answer in answers {
            let tab = self.tab(answer.tab);
            if tab.is_some_and(|tab| tab.program_question == Some(answer.number)) {
                self.forget_program_question(answer.tab);
                let Answer {
                    tab,
                    website,
                    around,
                    topic,
                    ..
                } = answer;
                self.ask(tab, website, around, topic, Asker::Program);
            }
        }
    }

    /// The user allowed it.
    pub(super) fn open_program(&self, topic: QuestionTopic) {
        if let QuestionTopic::Program {
            program: Some(_),
            address,
        } = topic
        {
            self.shared.environment.programs.open(escape(&address.0));
        }
    }

    /// Another page took the place of the one that asked.
    pub(super) fn forget_program(&mut self, id: TabId) {
        if let Some(tab) = self.tab_mut(id) {
            tab.program_question = None;
        }
        self.forget_program_question(id);
    }
}

/// None if no program may get the address.
fn scheme(address: &str) -> Option<String> {
    let (scheme, _) = address.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    let is_valid = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte));
    (is_valid && !FORBIDDEN.contains(&&*scheme)).then_some(scheme)
}

/// Programs get the address as an argument. Without quotes and spaces it cannot become several ones.
fn escape(address: &str) -> String {
    let mut escaped = String::with_capacity(address.len());
    for byte in address.bytes() {
        if byte.is_ascii_alphanumeric() || b";/?:@&=+$,-_.!~*'()#[]%".contains(&byte) {
            escaped.push(byte.into());
        } else {
            // Writing into a string cannot fail.
            let _ = write!(escaped, "%{byte:02X}");
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_stays_one_argument() {
        assert_eq!(
            escape("mailto:a@b.example?subject=\"x\" /y `z`&body=ü"),
            "mailto:a@b.example?subject=%22x%22%20/y%20%60z%60&body=%C3%BC"
        );
    }

    #[test]
    fn parts_of_the_system_are_out_of_reach() {
        assert_eq!(scheme("MailTo:a@b.example").as_deref(), Some("mailto"));
        assert_eq!(scheme("web+x.y-z:1").as_deref(), Some("web+x.y-z"));
        for address in [
            "FILE:///etc/hosts",
            "search-ms:x",
            "-x:y",
            "a b:c",
            ":x",
            "x",
        ] {
            assert_eq!(scheme(address), None, "{address}");
        }
    }
}
