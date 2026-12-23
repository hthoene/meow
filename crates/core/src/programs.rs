use std::fmt::Debug;

type Found = Box<dyn FnOnce(Option<String>) + Send>;

/// Hands addresses to the programs that the system has for them. The methods return at once.
pub trait Programs: Debug + Sync {
    /// Looks for the program that opens addresses with this scheme. Calls `found` on another thread with
    /// its name, or with none if the system knows no such program.
    fn find(&self, scheme: String, found: Found);
    /// Opens an address with this program.
    fn open(&self, address: String);
}

#[cfg(test)]
thread_local! {
    /// What was opened.
    pub(crate) static OPENED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
/// There is only one for mails.
#[derive(Debug)]
pub(crate) struct TestPrograms;

#[cfg(test)]
impl Programs for TestPrograms {
    fn find(&self, scheme: String, found: Found) {
        found((scheme == "mailto").then(|| "Mail".to_owned()));
    }
    fn open(&self, address: String) {
        OPENED.with_borrow_mut(|opened| opened.push(address));
    }
}
