//! What the network of the second storage does for an exchange. CEF crashes if nobody wants to know the end.

use cef::{
    CompletionCallback, ImplCompletionCallback, RequestContext, WrapCompletionCallback, rc::Rc,
    wrap_completion_callback,
};
use meow_core::ProfileId;

use crate::{
    profile::Profile,
    state::{Job, post},
};

wrap_completion_callback! {
    struct NetworkDone {
        profile: ProfileId,
    }

    impl CompletionCallback {
        fn on_complete(&self) {
            post(Job::ContinueExchange(self.profile));
        }
    }
}

/// `action` has to pass on the callback, with which the exchange goes on. None if there is no second storage.
pub(super) fn ask_network(
    profile: &Profile,
    action: impl FnOnce(&mut RequestContext, Option<&mut CompletionCallback>),
) -> Option<()> {
    let mut callback = NetworkDone::new(profile.id);
    let accounts = &profile.accounts;
    accounts.with_context(|context| action(context, Some(&mut callback)))
}
