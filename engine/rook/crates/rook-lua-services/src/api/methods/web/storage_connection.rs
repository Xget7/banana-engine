//! RBXScriptConnection userdata for storage callbacks (DataStore OnUpdate
//! and MessagingService subscriptions), backed by a storage state's own
//! subscription list instead of a scene signal.

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;

use mlua::{UserData, UserDataFields, UserDataMethods, Value as LuaValue};

pub(super) struct SignalConnection {
    active: Rc<Cell<bool>>,
    disconnect: Rc<dyn Fn()>,
}

impl fmt::Debug for SignalConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignalConnection")
            .field("active", &self.active.get())
            .finish()
    }
}

impl SignalConnection {
    pub(super) fn new(active: Rc<Cell<bool>>, disconnect: Rc<dyn Fn()>) -> Self {
        Self { active, disconnect }
    }
}

impl UserData for SignalConnection {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "RBXScriptConnection");
        f.add_meta_field_with("__tostring", |lua| {
            lua.create_function(|_, _: LuaValue| Ok("Connection"))
        });
        f.add_field_method_get("Connected", |_, this| Ok(this.active.get()));
        f.add_field_method_get("connected", |_, this| Ok(this.active.get()));
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("Disconnect", |_, this, ()| {
            if this.active.replace(false) {
                (this.disconnect)();
            }
            Ok(())
        });
    }
}
