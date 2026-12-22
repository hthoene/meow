//! The channel between the pages of the interface and the core.
//!
//! Pages of the interface get `window.meow` with the function `send` for messages to the core. The
//! core answers through `window.meow.onmessage`. Web pages never get the object, and the main process
//! checks the sender again, because a hijacked page could send messages on its own.

use cef::{
    Browser, CefString, Frame, ImplFrame, ImplListValue, ImplProcessMessage,
    ImplRenderProcessHandler, ImplV8Context, ImplV8Handler, ImplV8Value, LoadHandler, ProcessId,
    ProcessMessage, RenderProcessHandler, V8Context, V8Handler, V8Propertyattribute, V8Value,
    WrapRenderProcessHandler, WrapV8Handler, process_message_create, rc::Rc,
    v8_context_get_current_context, v8_value_create_function, v8_value_create_object,
    wrap_render_process_handler, wrap_v8_handler,
};

use crate::{documents::Documents, interface};

const MESSAGE: &str = "meow";
const SEND: &str = "send";

wrap_render_process_handler! {
    pub(crate) struct Bridge;

    impl RenderProcessHandler {
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(Documents::new())
        }

        fn on_context_created(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            if let (Some(frame), Some(context)) = (frame, context)
                && is_interface(frame)
            {
                add_channel(context);
            }
        }
    }
}

fn is_interface(frame: &Frame) -> bool {
    frame.is_main() != 0 && interface::is_own_address(&CefString::from(&frame.url()).to_string())
}

fn add_channel(context: &V8Context) {
    let name = CefString::from(SEND);
    let mut send = v8_value_create_function(Some(&name), Some(&mut Send::new()));
    let mut channel = v8_value_create_object(None, None);
    if let (Some(channel), Some(global)) = (channel.as_mut(), context.global()) {
        let attribute = V8Propertyattribute::default();
        channel.set_value_bykey(Some(&name), send.as_mut(), attribute);
        global.set_value_bykey(Some(&CefString::from("meow")), Some(channel), attribute);
    }
}

wrap_v8_handler! {
    struct Send;

    impl V8Handler {
        fn execute(
            &self,
            _name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            arguments: Option<&[Option<V8Value>]>,
            _result: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            let text = arguments
                .and_then(|arguments| arguments.first()?.as_ref())
                .map(|text| CefString::from(&text.string_value()));
            let frame = v8_context_get_current_context().and_then(|context| context.frame());
            let mut message = process_message_create(Some(&CefString::from(MESSAGE)));
            let list = message.as_ref().and_then(ImplProcessMessage::argument_list);
            if let (Some(text), Some(frame), Some(list)) = (text, frame, list) {
                list.set_string(0, Some(&text));
                frame.send_process_message(ProcessId::BROWSER, message.as_mut());
            }
            1
        }
    }
}

/// The text of a message, if a page of the interface sent it.
pub(crate) fn received(frame: Option<&Frame>, message: Option<&ProcessMessage>) -> Option<String> {
    let message = message.filter(|_| frame.is_some_and(is_interface))?;
    let name = CefString::from(&message.name()).to_string();
    let text = (name == MESSAGE).then(|| message.argument_list())??;
    Some(CefString::from(&text.string(0)).to_string())
}

/// Hands a message over to a page of the interface.
pub(crate) fn deliver(frame: &Frame, message: &str) {
    if is_interface(frame) {
        // A JSON string is a valid JavaScript string.
        let text = serde_json::Value::from(message);
        let script = format!("window.meow?.onmessage?.({text})");
        frame.execute_java_script(Some(&CefString::from(script.as_str())), None, 0);
    }
}
