//! The channel between the pages of the interface and the core.
//!
//! Pages of the interface get `window.meow` with the function `send` for messages to the core. The
//! core answers through `window.meow.onmessage`. Pages of modules get the same, but what they send goes
//! to their module only. Web pages never get the object, and the main process checks the sender again,
//! because a hijacked page could send messages on its own.

use cef::{
    Browser, CefString, Frame, ImplFrame, ImplListValue, ImplProcessMessage,
    ImplRenderProcessHandler, ImplV8Context, ImplV8Handler, ImplV8Value, LoadHandler, ProcessId,
    ProcessMessage, RenderProcessHandler, V8Context, V8Handler, V8Propertyattribute, V8Value,
    WrapRenderProcessHandler, WrapV8Handler, process_message_create, rc::Rc,
    v8_context_get_current_context, v8_value_create_function, v8_value_create_object,
    wrap_render_process_handler, wrap_v8_handler,
};

use crate::{
    content_size, deliveries, document_view, documents::Documents, first_paint, hang, interface,
    page_scheme, page_use,
};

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
            let (Some(frame), Some(context)) = (frame, context) else {
                return;
            };
            if interface::is_module_page(&page_scheme::main_frame_address(frame)) {
                remove_connections(context);
            }
            if frame.is_main() != 0
                && interface::is_own_address(&address(frame))
            {
                add_channel(context);
            }
        }

        fn on_context_released(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            if let (Some(frame), Some(context)) = (frame, context) {
                page_use::forget(frame, context);
                document_view::forget(frame, context);
            }
        }

        fn on_process_message_received(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _source: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> i32 {
            let (frame, message) = (frame.as_deref(), message.as_deref());
            let is_known = page_use::answer(frame, message)
                || document_view::obey(frame, message)
                || deliveries::confirm(frame, message)
                || first_paint::answer(frame, message)
                || content_size::answer(frame, message)
                || hang::answer(frame, message);
            is_known.into()
        }
    }
}

fn address(frame: &Frame) -> String {
    CefString::from(&frame.url()).to_string()
}

fn is_interface(frame: &Frame) -> bool {
    frame.is_main() != 0 && interface::is_interface(&address(frame))
}

/// No content security policy covers WebRTC, so pages of modules and the frames in them do without it.
fn remove_connections(context: &V8Context) {
    if let Some(global) = context.global() {
        for name in ["RTCPeerConnection", "webkitRTCPeerConnection"] {
            global.delete_value_bykey(Some(&CefString::from(name)));
        }
    }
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

/// A message by who sent it.
pub(crate) enum Received {
    /// A page of the interface, for the core.
    Interface(String),
    /// A page that belongs to a module, for this module. The text is JSON.
    ModulePage { address: String, text: String },
}

/// The message, if a page of Meow or of a module sent it.
pub(crate) fn received(
    frame: Option<&Frame>,
    message: Option<&ProcessMessage>,
) -> Option<Received> {
    let (frame, message) = (frame.filter(|frame| frame.is_main() != 0)?, message?);
    let address = address(frame);
    let name = CefString::from(&message.name()).to_string();
    if name != MESSAGE || !interface::is_own_address(&address) {
        return None;
    }
    let text = CefString::from(&message.argument_list()?.string(0)).to_string();
    Some(if interface::is_interface(&address) {
        Received::Interface(text)
    } else {
        Received::ModulePage { address, text }
    })
}

/// Hands a message over to a page of the interface.
pub(crate) fn deliver(frame: &Frame, message: &str) {
    if is_interface(frame) {
        run(frame, message);
    }
}

/// Hands a message over to a page of this module. Returns false if something else is there by now.
pub(crate) fn deliver_to_module(frame: &Frame, module: &str, message: &str) -> bool {
    let is_there = interface::host(&address(frame)) == Some(module) && !is_interface(frame);
    if is_there {
        run(frame, message);
    }
    is_there
}

fn run(frame: &Frame, message: &str) {
    // A JSON string is a valid JavaScript string.
    let text = serde_json::Value::from(message);
    let script = format!("window.meow?.onmessage?.({text})");
    frame.execute_java_script(Some(&CefString::from(script.as_str())), None, 0);
}
