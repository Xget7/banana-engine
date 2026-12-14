//! The `profiling` crate's macros over a recorder that lives in the
//! module: every `scope!` Rook marks becomes a node in a call tree, with
//! how many times it ran and for how long (its callees included). Off
//! until [`record`] turns it on, and then one flag read per scope.
//!
//! One thread records: a tab's module has one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Node {
    name: String,
    parent: usize,
    children: HashMap<String, usize>,
    calls: u64,
    nanos: u64,
}

struct Tree {
    /// Node 0 is the root, which no scope names.
    nodes: Vec<Node>,
    at: usize,
}

impl Default for Tree {
    fn default() -> Self {
        Self {
            nodes: vec![Node::default()],
            at: 0,
        }
    }
}

thread_local! {
    static TREE: RefCell<Tree> = RefCell::default();
}

/// Whether scopes are being recorded.
#[inline]
pub fn recording() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Start recording from nothing, or stop and keep what was recorded for
/// [`report`].
pub fn record(on: bool) {
    if on {
        TREE.with_borrow_mut(|t| *t = Tree::default());
    }
    ON.store(on, Ordering::Relaxed);
}

/// What was recorded, one scope a line, parents before children and the
/// costliest first: depth, calls, microseconds, name.
pub fn report() -> String {
    TREE.with_borrow(|t| {
        let mut out = String::new();
        let mut stack = vec![(0usize, 0usize)];
        while let Some((node, depth)) = stack.pop() {
            let n = &t.nodes[node];
            if node != 0 {
                out.push_str(&format!(
                    "{}\t{}\t{}\t{}\n",
                    depth - 1,
                    n.calls,
                    n.nanos / 1000,
                    n.name.replace(['\t', '\n'], " ")
                ));
            }
            let mut children: Vec<usize> = n.children.values().copied().collect();
            // Popped last first, so the costliest child comes out first.
            children.sort_by_key(|&c| t.nodes[c].nanos);
            stack.extend(children.into_iter().map(|c| (c, depth + 1)));
        }
        out
    })
}

/// A scope being timed; made by [`scope!`].
pub struct Scope(Option<Instant>);

impl Scope {
    #[inline]
    pub fn idle() -> Self {
        Self(None)
    }

    pub fn enter(name: &str, data: Option<&str>) -> Self {
        TREE.with_borrow_mut(|t| {
            t.descend(name);
            if let Some(data) = data {
                t.descend(data);
            }
        });
        Self(Some(Instant::now()))
    }
}

impl Tree {
    fn descend(&mut self, name: &str) {
        let at = self.at;
        self.at = match self.nodes[at].children.get(name) {
            Some(&child) => child,
            None => {
                let child = self.nodes.len();
                self.nodes.push(Node {
                    name: name.to_owned(),
                    parent: at,
                    ..Node::default()
                });
                self.nodes[at].children.insert(name.to_owned(), child);
                child
            }
        };
    }
}

/// End the innermost scope, which began at `start`.
fn leave(start: Instant) {
    let nanos = start.elapsed().as_nanos() as u64;
    TREE.with_borrow_mut(|t| {
        // Recording that started again inside this scope left a new tree
        // with nothing to end.
        if t.at != 0 {
            let n = &mut t.nodes[t.at];
            n.calls += 1;
            n.nanos += nanos;
            t.at = n.parent;
        }
    });
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Some(start) = self.0 {
            leave(start);
        }
    }
}

/// A scope with data is two nodes, the data's under the name's: this ends
/// the data's, and the [`Scope`] inside ends the name's as it drops next.
pub struct Tagged(pub Scope);

impl Drop for Tagged {
    fn drop(&mut self) {
        if let Some(start) = self.0.0 {
            leave(start);
        }
    }
}

#[macro_export]
macro_rules! scope {
    ($name:expr) => {
        let _profiling_scope = if $crate::recording() {
            $crate::Scope::enter($name, None)
        } else {
            $crate::Scope::idle()
        };
    };
    ($name:expr, $data:expr) => {
        let _profiling_scope = $crate::Tagged(if $crate::recording() {
            $crate::Scope::enter($name, Some($data))
        } else {
            $crate::Scope::idle()
        });
    };
}

#[cfg(feature = "procmacros")]
pub use profiling_procmacros::{all_functions, function, skip};

/// The path of the function `f` was declared in, for [`function_scope!`].
pub fn function_name<T>(_: T) -> &'static str {
    let name = std::any::type_name::<T>();
    name.strip_suffix("::f").unwrap_or(name)
}

#[macro_export]
macro_rules! function_scope {
    () => {
        let _profiling_scope = if $crate::recording() {
            fn f() {}
            $crate::Scope::enter($crate::function_name(f), None)
        } else {
            $crate::Scope::idle()
        };
    };
    ($data:expr) => {
        let _profiling_scope = $crate::Tagged(if $crate::recording() {
            fn f() {}
            $crate::Scope::enter($crate::function_name(f), Some($data))
        } else {
            $crate::Scope::idle()
        });
    };
}

#[macro_export]
macro_rules! register_thread {
    () => {};
    ($name:expr) => {};
}

#[macro_export]
macro_rules! finish_frame {
    () => {};
}
