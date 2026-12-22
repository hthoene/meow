//! What belongs to one running add-on, and the services of the browser itself.

use meow_module_api::{Context, LogLevel, Permission};
use wasmtime::{StoreLimits, StoreLimitsBuilder, component::ResourceTable};

use crate::{
    bindings::{host, types},
    parse::name,
};

pub(crate) struct State {
    pub(crate) context: Context,
    pub(crate) resources: ResourceTable,
    pub(crate) limits: StoreLimits,
}

impl State {
    pub(crate) fn new(context: Context, memory: usize) -> Self {
        let limits = StoreLimitsBuilder::new()
            .memory_size(memory)
            .trap_on_grow_failure(true);
        Self {
            context,
            resources: ResourceTable::new(),
            limits: limits.build(),
        }
    }
}

impl types::Host for State {}

impl host::Host for State {
    fn get_info(&mut self) -> host::Info {
        let info = self.context.info();
        host::Info {
            api: info.api.to_string(),
            version: info.version.clone(),
            platform: info.platform.to_string(),
            locale: info.locale.clone(),
            features: info.features.clone(),
        }
    }

    fn log(&mut self, level: String, message: String) {
        let level = LogLevel::parse(&level).unwrap_or(LogLevel::Info);
        self.context.log(level, &message);
    }

    fn has_permission(&mut self, permission: String) -> bool {
        Permission::parse(&permission).is_some_and(|known| self.context.has_permission(known))
    }

    fn request_permission(&mut self, permission: String) -> Result<(), types::Error> {
        let permission = name(Permission::parse, "permission", &permission)?;
        Ok(self.context.request_permission(permission)?)
    }
}
