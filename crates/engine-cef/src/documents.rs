//! Prepares documents in the process that shows the page: adds the styles and scripts of modules and
//! follows the colour scheme and the size.
//!
//! The document has to wait for them, because its own scripts must not run first. CEF has no message
//! that waits for an answer, so the document asks with a synchronous request.

use cef::{
    Browser, CefString, Frame, ImplFrame, ImplLoadHandler, ImplV8Context, ImplV8Value, LoadHandler,
    TransitionType, V8Context, V8Value, WrapLoadHandler, rc::Rc, wrap_load_handler,
};

use crate::{
    canvas, document_view, error_page, interface, manifest, page_code::LOAD_ADDITIONS, page_use,
    zoom,
};

wrap_load_handler! {
    pub(crate) struct Documents;

    impl LoadHandler {
        /// The document exists, but nothing of its content yet.
        fn on_load_start(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition: TransitionType,
        ) {
            let Some(frame) = frame else { return };
            let address = CefString::from(&frame.url()).to_string();
            let is_website = address.starts_with("https://") || address.starts_with("http://");
            let is_own = interface::is_own_address(&address);
            let is_main = frame.is_main() != 0;
            if is_own && !is_main {
                return;
            }
            if let Some(mut context) = frame.v8_context().filter(|context| context.enter() != 0) {
                if is_main {
                    zoom::watch(&context);
                }
                if is_main && error_page::is_error(&address) {
                    error_page::prepare(&context);
                } else if is_main && !is_own {
                    canvas::watch(&context);
                }
                if !is_own {
                    page_use::watch(frame, &context);
                }
                if is_main && is_website {
                    manifest::watch(&context);
                }
                // Nothing is added to local files, but a module can show them in its own way.
                if is_website || (is_main && address.starts_with("file://")) {
                    add(frame, &mut context);
                }
                context.exit();
            }
        }

        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            if let Some(frame) = frame {
                document_view::finish(frame);
            }
        }
    }
}

fn add(frame: &Frame, context: &mut V8Context) {
    let Some(scripts) = run(context, &CefString::from(LOAD_ADDITIONS)) else {
        return;
    };
    for index in 0..scripts.array_length() {
        if let Some(script) = scripts.value_byindex(index) {
            // One broken script must not stop the others.
            run(context, &CefString::from(&script.string_value()));
        }
    }
    let view = scripts.value_bykey(Some(&CefString::from("view")));
    if let Some(view) = view.filter(|view| view.is_object() != 0) {
        document_view::prepare(frame, context, view);
    }
}

/// The content security policy of the page does not apply to this. Returns none if it failed.
pub(crate) fn run(context: &V8Context, script: &CefString) -> Option<V8Value> {
    let mut result = None;
    let mut exception = None;
    let succeeded = context.eval(
        Some(script),
        None,
        0,
        Some(&mut result),
        Some(&mut exception),
    );
    result.filter(|_| succeeded != 0)
}
