//! Finds the description that a website brings along if it can be installed.
//!
//! CEF does not tell, so the page looks for the link to it once it has loaded. Nothing is requested for that.

use cef::{
    CefString, Frame, ImplFrame, ImplListValue, ImplProcessMessage, ImplV8Context, ImplV8Handler,
    ImplV8Value, ProcessId, ProcessMessage, V8Context, V8Handler, V8Value, WrapV8Handler,
    process_message_create, rc::Rc, v8_context_get_current_context, v8_value_create_function,
    wrap_v8_handler,
};
use meow_core::TabEvent;

const MESSAGE: &str = "manifest";

const WATCH: &str = r#"
((report) => {
  addEventListener('load', () => {
    const link = document.querySelector('link[rel~="manifest" i]');
    if (link?.href) report(link.href);
  }, { once: true });
})"#;

/// Starts to watch a new document, in the process that shows it.
pub(crate) fn watch(context: &V8Context) {
    let mut watch = None;
    context.eval(
        Some(&CefString::from(WATCH)),
        None,
        0,
        Some(&mut watch),
        Some(&mut None),
    );
    let report =
        v8_value_create_function(Some(&CefString::from("report")), Some(&mut Report::new()));
    if let Some(watch) = watch {
        watch.execute_function(None, Some(&[report]));
    }
}

wrap_v8_handler! {
    struct Report;

    impl V8Handler {
        fn execute(
            &self,
            _name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            arguments: Option<&[Option<V8Value>]>,
            _result: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            let address = arguments
                .and_then(|arguments| arguments.first()?.as_ref())
                .map(|address| CefString::from(&address.string_value()));
            let frame = v8_context_get_current_context().and_then(|context| context.frame());
            let mut message = process_message_create(Some(&CefString::from(MESSAGE)));
            let list = message.as_ref().and_then(ImplProcessMessage::argument_list);
            if let (Some(address), Some(frame), Some(list)) = (address, frame, list) {
                list.set_string(0, Some(&address));
                frame.send_process_message(ProcessId::BROWSER, message.as_mut());
            }
            1
        }
    }
}

/// What a page tells, if a message is about this.
pub(crate) fn received(
    frame: Option<&Frame>,
    message: Option<&ProcessMessage>,
) -> Option<TabEvent> {
    let frame = frame.filter(|frame| frame.is_main() != 0)?;
    let message = message?;
    let name = CefString::from(&message.name()).to_string();
    let list = (name == MESSAGE).then(|| message.argument_list())??;
    Some(TabEvent::ManifestFound {
        page: CefString::from(&frame.url()).to_string(),
        manifest: CefString::from(&list.string(0)).to_string(),
    })
}
