//! Connects the module to the browser.

use std::sync::Arc;

use meow_module_api::{Context, Event, Module, Result, StartReason, pages::DocumentViewer};

use crate::{manifest::ENABLED, viewer::Viewer};

pub(crate) struct JsonXml;

impl Module for JsonXml {
    fn start(&mut self, context: &Context, _reason: &StartReason) -> Result<()> {
        apply(context)
    }

    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        match event {
            Event::SettingChanged(_) => apply(context),
            _ => Ok(()),
        }
    }
}

fn apply(context: &Context) -> Result<()> {
    let value = context
        .settings()
        .and_then(|settings| settings.get(ENABLED));
    let is_disabled = value.is_ok_and(|value| value.as_bool() == Some(false));
    let viewer = (!is_disabled).then(|| Arc::new(Viewer::new()) as Arc<dyn DocumentViewer>);
    context.pages()?.set_document_viewer(viewer)
}
