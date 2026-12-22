//! Finds out whether a page plays sound or records something.
//!
//! CEF does not tell that about pages in the style of Chrome. Sound can come from objects that are in no
//! document, so the developer tools look for them in the memory of the page. That takes a moment and
//! only happens before Meow closes a tab on its own.

use cef::Browser;
use meow_core::TabId;
use serde_json::{Value, json};

use super::{Inspector, Outcome, Question, State};

/// Gets all objects that can have listeners. Among them is everything that plays or records, but also
/// prototypes, which only look like it. The track of a stream is no object until the page asks for it.
const PLAYS: &str = "function () {
  return this.some((object) => {
    if (Object.hasOwn(object, 'constructor')) return false;
    if (object instanceof HTMLMediaElement) {
      const isAudible = object.srcObject || (!object.muted && object.volume > 0);
      return !object.paused && !object.ended && Boolean(isAudible);
    }
    if (object instanceof AudioContext) return object.state === 'running';
    if (globalThis.RTCPeerConnection && object instanceof RTCPeerConnection) {
      return object.connectionState === 'connected';
    }
    if (globalThis.MediaRecorder && object instanceof MediaRecorder) {
      return object.state === 'recording';
    }
    if (globalThis.MediaStream && object instanceof MediaStream) return object.active;
    return globalThis.MediaStreamTrack && object instanceof MediaStreamTrack
      ? object.readyState === 'live'
      : false;
  });
}";

/// The number of the question it is for, and the step whose answer comes next.
#[derive(Clone, Copy)]
pub(super) struct Look {
    number: i32,
    step: Step,
}

#[derive(Clone, Copy)]
enum Step {
    FindKind,
    FindObjects,
    AskObjects,
}

impl Inspector {
    fn look(&mut self, method: &str, parameters: &Value, number: i32, step: Step) {
        let question = Question::Media(Look { number, step });
        self.ask(method, parameters, Some(question));
    }

    /// Whatever goes wrong, the page counts as one in use.
    pub(super) fn continue_look(&mut self, look: Look, answer: &Value) -> Option<Outcome> {
        let Look { number, step } = look;
        match step {
            Step::FindKind => {
                if let Some(kind) = answer.pointer("/result/objectId") {
                    let parameters = json!({ "prototypeObjectId": kind, "objectGroup": GROUP });
                    self.look(
                        "Runtime.queryObjects",
                        &parameters,
                        number,
                        Step::FindObjects,
                    );
                    return None;
                }
            }
            Step::FindObjects => {
                if let Some(objects) = answer.pointer("/objects/objectId") {
                    let parameters = json!({
                        "objectId": objects,
                        "functionDeclaration": PLAYS,
                        "returnByValue": true,
                    });
                    self.look(
                        "Runtime.callFunctionOn",
                        &parameters,
                        number,
                        Step::AskObjects,
                    );
                    return None;
                }
            }
            Step::AskObjects => {
                let group = json!({ "objectGroup": GROUP });
                self.ask("Runtime.releaseObjectGroup", &group, None);
                let plays = answer.pointer("/result/value").and_then(Value::as_bool);
                return Some(Outcome::Media(number, plays.unwrap_or(true)));
            }
        }
        Some(Outcome::Media(number, true))
    }
}

/// Keeps the objects until they are asked.
const GROUP: &str = "meow-media";

impl State {
    /// Answers the question with this number for everything in the memory of the page.
    pub(crate) fn look_for_media(&self, tab: TabId, browser: &Browser, number: i32) {
        self.connect_inspector(tab, browser);
        let parameters = json!({ "expression": "EventTarget.prototype", "objectGroup": GROUP });
        self.with_inspector(tab, |inspector| {
            inspector.look("Runtime.evaluate", &parameters, number, Step::FindKind);
        });
    }
}
