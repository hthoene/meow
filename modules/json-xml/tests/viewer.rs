//! Runs the module like the browser does.

use std::sync::Arc;

use meow_module_api::{
    Event, Grants, StartReason, event::SettingChange, host::ModuleRunner, pages::Document,
    tabs::TabId, testing::TestHost,
};
use meow_module_json_xml::MODULE;

#[test]
fn json_is_shown_until_the_user_switches_it_off() {
    let host = Arc::new(TestHost::new());
    let manifest = MODULE.manifest();
    let grants = Grants::new(manifest.permissions.clone());
    let create = || MODULE.create();
    let reason = StartReason::Normal;
    let mut module = ModuleRunner::start(manifest, create, host.clone(), grants, &reason).unwrap();

    let viewer = host.document_viewer().unwrap();
    let mut document = Document::new("file:///home/a/b.json", "", TabId::from_raw(1));
    document.mime = "application/json";
    assert!(viewer.view(&document).is_some());
    document.main_frame = false;
    assert!(viewer.view(&document).is_none());

    host.set_setting("enabled", false);
    let change = SettingChange::new("enabled", false);
    module.deliver(&Event::SettingChanged(change)).unwrap();
    assert!(host.document_viewer().is_none());
}
