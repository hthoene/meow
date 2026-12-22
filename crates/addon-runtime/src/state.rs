//! What belongs to one running add-on, and the services of the browser itself.

use meow_module_api::{Context, LogLevel, Permission};
use wasmtime::{ResourceLimiter, component::ResourceTable};

use crate::{
    bindings::{host, types},
    parse::name,
};

/// A component can consist of many modules, each with memories and tables of its own. Real ones need a few.
const MAX_PARTS: usize = 32;
/// What an entry of a table takes at most.
const TABLE_ENTRY_BYTES: usize = 16;

/// Counts everything that an add-on occupies together. Too much of it ends the add-on.
pub(crate) struct Usage {
    used: usize,
    limit: usize,
}

impl Usage {
    fn grow(&mut self, bytes: usize) -> wasmtime::Result<bool> {
        let used = self.used.saturating_add(bytes);
        if used > self.limit {
            wasmtime::bail!("the add-on needs more memory than {} bytes", self.limit);
        }
        self.used = used;
        Ok(true)
    }
}

impl ResourceLimiter for Usage {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if maximum.is_some_and(|maximum| desired > maximum) {
            return Ok(false);
        }
        self.grow(desired.saturating_sub(current))
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if maximum.is_some_and(|maximum| desired > maximum) {
            return Ok(false);
        }
        let entries = desired.saturating_sub(current);
        self.grow(entries.saturating_mul(TABLE_ENTRY_BYTES))
    }

    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        Err(error.context("the memory of this computer is not enough for the add-on"))
    }

    fn table_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        Err(error.context("the memory of this computer is not enough for the add-on"))
    }

    fn instances(&self) -> usize {
        MAX_PARTS
    }

    fn tables(&self) -> usize {
        MAX_PARTS
    }

    fn memories(&self) -> usize {
        MAX_PARTS
    }
}

pub(crate) struct State {
    pub(crate) context: Context,
    pub(crate) resources: ResourceTable,
    pub(crate) limits: Usage,
}

impl State {
    pub(crate) fn new(context: Context, memory: usize) -> Self {
        Self {
            context,
            resources: ResourceTable::new(),
            limits: Usage {
                used: 0,
                limit: memory,
            },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_an_add_on_occupies_counts_together() {
        let mut usage = Usage {
            used: 0,
            limit: 1000,
        };
        assert!(usage.memory_growing(0, 400, None).unwrap());
        assert!(usage.memory_growing(400, 500, None).unwrap());
        assert!(!usage.memory_growing(0, 100, Some(50)).unwrap());
        assert!(usage.table_growing(0, 20, None).unwrap());
        // A second memory gets only what is left.
        assert!(usage.memory_growing(0, 181, None).is_err());
        assert!(usage.table_growing(20, 32, None).is_err());
        assert!(usage.memory_growing(0, 180, None).unwrap());
    }
}
