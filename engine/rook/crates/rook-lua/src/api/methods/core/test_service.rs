//! TestService: an offline registry of Luau tests and the run loop that
//! executes them, plus the TestCase, TestSuite, TestResult, TestRunResult
//! and TestFailure objects it hands back.
//!
//! The registry lives in this Lua state's registry, so two runtimes never
//! share tests or results. The run loop is Luau (`test_service/runner.luau`)
//! because a test callback may yield: Rust can start a run but cannot wait
//! inside a callback. Everything that does not yield is done here.

mod assertions;
mod test_case;

use crate::api::methods::create_instance;
use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Function, Lua, MultiValue, RegistryKey, Table, UserData, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::FxHashMap;

use crate::api::instance::push_instance;
use crate::api::methods::instances::bindables::dictionary_key;
use crate::api::methods::{RawMethod, ret_instances};
use crate::runtime::ctx::args::{Args, format_number};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, lua_error_message, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::{Job, MessageType};

const DEFAULT_TIMEOUT: f64 = 30.0;
const MAX_TIMEOUT: f64 = 86_400.0;
const MAX_FAILURES: usize = 1000;
const NO_MESSAGE: &str = "Test callback raised a non-string error value; no message could be \
                          extracted. Throw a string to report a failure message.";
pub(super) const END_TEST: &str = "\u{1}rook.test_service.EndTest";
const RUNNER: &str = include_str!("test_service/runner.luau");

#[derive(Clone)]
struct Suite {
    name: String,
    tags: Vec<String>,
    timeout: f64,
}

struct Case {
    instance: InstanceId,
    suite: String,
    name: String,
    id: String,
    callback: Function,
    tags: Vec<String>,
    timeout: f64,
}

struct StoredFailure {
    actual: Option<RegistryKey>,
    expected: Option<RegistryKey>,
    source: Option<InstanceId>,
}

struct Current {
    index: usize,
    instance: InstanceId,
    started: f64,
    failures: Vec<InstanceId>,
    passed: i32,
    failed: i32,
    require_stopped: bool,
    context: InstanceId,
}

struct Run {
    result: InstanceId,
    selected: Vec<usize>,
    results: Vec<Option<InstanceId>>,
    started: f64,
}

#[derive(Default)]
struct TestState {
    suites: FxHashMap<InstanceId, Suite>,
    suite_by_name: FxHashMap<String, InstanceId>,
    cases: Vec<Case>,
    running: bool,
    current: Option<Current>,
    run: Option<Run>,
    failures: FxHashMap<InstanceId, StoredFailure>,
    result_failures: FxHashMap<InstanceId, Vec<InstanceId>>,
    run_tests: FxHashMap<InstanceId, Vec<InstanceId>>,
    tags: FxHashMap<InstanceId, Vec<String>>,
    skips: FxHashMap<InstanceId, Option<String>>,
    event_scheduled: bool,
}

#[derive(Clone)]
struct StateHandle(Rc<RefCell<TestState>>);

impl UserData for StateHandle {}

fn state(lua: &Lua) -> ApiResult<StateHandle> {
    if let Some(ud) = lua.named_registry_value::<Option<mlua::AnyUserData>>("rook.test_service")?
        && let Ok(handle) = ud.borrow::<StateHandle>()
    {
        return Ok(handle.clone());
    }
    let handle = StateHandle(Rc::new(RefCell::new(TestState::default())));
    let ud = lua.create_userdata(handle.clone())?;
    lua.set_named_registry_value("rook.test_service", ud)?;
    Ok(handle)
}

fn lua_err(e: &mlua::Error) -> ScriptError {
    ScriptError(lua_error_message(e))
}

fn now(lua: &Lua) -> f64 {
    with_world(lua, |w| w.scheduler.now())
}

fn service_id(lua: &Lua) -> Option<InstanceId> {
    with_world(lua, |w| w.dom.find_service("TestService"))
}

fn ensure_enabled(lua: &Lua) -> ApiResult<()> {
    let enabled = service_id(lua)
        .is_some_and(|id| with_world(lua, |w| w.dom.bool_property(id, "Enabled") == Some(true)));
    if enabled {
        Ok(())
    } else {
        Err(ScriptError(
            "TestService is not enabled in this session".to_owned(),
        ))
    }
}

fn set_prop(lua: &Lua, id: InstanceId, name: &str, value: Value) -> ApiResult<()> {
    with_world(lua, |world| world.dom.set_property_by_name(id, name, value))
        .map_err(ScriptError::from)
}

fn enum_item(enum_name: &str, item: &str) -> u32 {
    let db = rook_reflection::database();
    let id = db.enum_by_name(enum_name).expect("enum in the database").id;
    rook_reflection::enum_item_value(id, item).expect("enum item in the database")
}

fn update_test_count(lua: &Lua, count: usize) -> ApiResult<()> {
    if let Some(id) = service_id(lua) {
        with_world(lua, |world| {
            world
                .dom
                .set_property_by_name(id, "TestCount", Value::Int32(count as i32))
        })
        .map_err(ScriptError::from)?;
    }
    Ok(())
}

fn schedule_registry_changed(lua: &Lua, handle: &StateHandle) -> ApiResult<()> {
    let h = handle.0.clone();
    {
        let mut state = h.borrow_mut();
        if state.event_scheduled {
            return Ok(());
        }
        state.event_scheduled = true;
    }
    let func = lua.create_function(move |lua, ()| {
        h.borrow_mut().event_scheduled = false;
        if let Some(id) = service_id(lua) {
            fire(lua, &SignalKey::event(id, "TestRegistryChanged"), &[]);
        }
        Ok(())
    })?;
    with_world(lua, |world| {
        world.scheduler.schedule(
            Queue::Task,
            0.0,
            Job::Call {
                func,
                args: Vec::new(),
                legacy_since: None,
            },
        );
    });
    Ok(())
}

#[derive(Default)]
struct Options {
    tags: Vec<String>,
    timeout: Option<f64>,
    given: bool,
}

fn parse_options(a: &Args, i: usize) -> ApiResult<Options> {
    match a.get(i) {
        LuaValue::Nil => Ok(Options::default()),
        LuaValue::Table(t) => {
            let tags = match t.raw_get::<LuaValue>("Tags").map_err(|e| lua_err(&e))? {
                LuaValue::Nil => Vec::new(),
                value => tags_of(
                    &value,
                    "Tags must be an array of strings",
                    "TestService registration: every entry in 'Tags' must be a string.",
                )?,
            };
            let timeout = match t
                .raw_get::<LuaValue>("TimeoutSec")
                .map_err(|e| lua_err(&e))?
            {
                LuaValue::Nil => None,
                value => Some(timeout_of(&value)?),
            };
            Ok(Options {
                tags,
                timeout,
                given: !t.is_empty(),
            })
        }
        _ => Err(a.wrong(i, "table")),
    }
}

fn tags_of(value: &LuaValue, not_an_array: &str, not_a_string: &str) -> ApiResult<Vec<String>> {
    let LuaValue::Table(t) = value else {
        return Err(ScriptError(not_an_array.to_owned()));
    };
    let len = t.raw_len();
    let mut tags = Vec::with_capacity(len);
    for value in t.sequence_values::<LuaValue>() {
        let LuaValue::String(s) = value.map_err(|e| lua_err(&e))? else {
            return Err(ScriptError(not_a_string.to_owned()));
        };
        tags.push(s.to_string_lossy());
    }
    for pair in t.pairs::<LuaValue, LuaValue>() {
        let (key, _) = pair.map_err(|e| lua_err(&e))?;
        match key {
            LuaValue::Integer(i) if i >= 1 && i as usize <= len => {}
            _ => return Err(ScriptError(not_an_array.to_owned())),
        }
    }
    Ok(tags)
}

fn timeout_of(value: &LuaValue) -> ApiResult<f64> {
    let seconds = match value {
        LuaValue::Integer(i) => *i as f64,
        LuaValue::Number(n) => *n,
        _ => {
            return Err(ScriptError(
                "TimeoutSec must be a number from 0 to 86400".to_owned(),
            ));
        }
    };
    if !(0.0..=MAX_TIMEOUT).contains(&seconds) {
        return Err(ScriptError(format!(
            "TestService registration: 'TimeoutSec' must be from 0 to {MAX_TIMEOUT} seconds (0 \
             means TestService sets no timeout; the place's script timeout still applies)."
        )));
    }
    Ok(seconds)
}

fn same_tags(a: &[String], b: &[String]) -> bool {
    let mut a = a.to_vec();
    let mut b = b.to_vec();
    a.sort();
    b.sort();
    a == b
}

fn table_has_eq(t: &Table) -> ApiResult<bool> {
    let Some(mt) = t.metatable() else {
        return Ok(false);
    };
    let eq = mt.raw_get::<LuaValue>("__eq").map_err(|e| lua_err(&e))?;
    Ok(!eq.is_nil())
}

fn operator_equal(lua: &Lua, a: &LuaValue, b: &LuaValue) -> ApiResult<bool> {
    const KEY: &str = "rook.test_service.equal";
    let equal = match lua.named_registry_value::<Option<Function>>(KEY)? {
        Some(equal) => equal,
        None => {
            let equal = lua
                .load("local a, b = ... return a == b")
                .set_name("=[rook] equal")
                .into_function()?;
            lua.set_named_registry_value(KEY, &equal)?;
            equal
        }
    };
    equal.call((a, b)).map_err(|e| lua_err(&e))
}

fn values_equal(lua: &Lua, a: &LuaValue, b: &LuaValue) -> ApiResult<bool> {
    values_equal_inner(lua, a, b, &mut rustc_hash::FxHashSet::default())
}

fn values_equal_inner(
    lua: &Lua,
    a: &LuaValue,
    b: &LuaValue,
    seen: &mut rustc_hash::FxHashSet<(usize, usize)>,
) -> ApiResult<bool> {
    let (x, y) = match (a, b) {
        (LuaValue::Table(x), LuaValue::Table(y)) => (x, y),
        (LuaValue::UserData(_), LuaValue::UserData(_)) => return operator_equal(lua, a, b),
        _ => return Ok(a == b),
    };
    if table_has_eq(x)? || table_has_eq(y)? {
        return operator_equal(lua, a, b);
    }
    let pair = (
        LuaValue::Table(x.clone()).to_pointer() as usize,
        LuaValue::Table(y.clone()).to_pointer() as usize,
    );
    if !seen.insert(pair) {
        return Ok(true);
    }
    let mut keys = 0;
    for entry in x.pairs::<LuaValue, LuaValue>() {
        let (key, left) = entry.map_err(|e| lua_err(&e))?;
        let right = y.raw_get::<LuaValue>(key).map_err(|e| lua_err(&e))?;
        if right.is_nil() || !values_equal_inner(lua, &left, &right, seen)? {
            return Ok(false);
        }
        keys += 1;
    }
    let mut other_keys = 0;
    for entry in y.pairs::<LuaValue, LuaValue>() {
        entry.map_err(|e| lua_err(&e))?;
        other_keys += 1;
    }
    Ok(keys == other_keys)
}

fn register_suite(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_enabled(lua)?;
    let name = a.string(0)?;
    if name.is_empty() {
        return Err(ScriptError(
            "TestService:RegisterSuite: the suite name must not be empty.".to_owned(),
        ));
    }
    let options = parse_options(a, 1)?;
    let timeout = options.timeout.unwrap_or(DEFAULT_TIMEOUT);
    let handle = state(lua)?;
    let existing = handle.0.borrow().suite_by_name.get(&name).copied();
    if let Some(id) = existing {
        let mismatch = {
            let state = handle.0.borrow();
            let suite = &state.suites[&id];
            options.given && (suite.timeout != timeout || !same_tags(&suite.tags, &options.tags))
        };
        if mismatch {
            return Err(ScriptError(format!(
                "TestService:RegisterSuite('{name}') was already registered with different options."
            )));
        }
        return Outcome::ret(lua, push_instance(lua, id)?);
    }
    let id = create_instance(lua, "TestSuite", &name)?;
    set_prop(lua, id, "SuiteName", Value::String(name.clone()))?;
    set_prop(lua, id, "TimeoutSec", Value::Float64(timeout))?;
    {
        let mut state = handle.0.borrow_mut();
        state.suites.insert(
            id,
            Suite {
                name: name.clone(),
                tags: options.tags.clone(),
                timeout,
            },
        );
        state.suite_by_name.insert(name, id);
        state.tags.insert(id, options.tags);
    }
    schedule_registry_changed(lua, &handle)?;
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn default_suite(lua: &Lua, handle: &StateHandle) -> ApiResult<InstanceId> {
    if let Some(id) = handle.0.borrow().suite_by_name.get("Default").copied() {
        return Ok(id);
    }
    let id = create_instance(lua, "TestSuite", "Default")?;
    set_prop(lua, id, "SuiteName", Value::String("Default".to_owned()))?;
    set_prop(lua, id, "TimeoutSec", Value::Float64(DEFAULT_TIMEOUT))?;
    let mut state = handle.0.borrow_mut();
    state.suites.insert(
        id,
        Suite {
            name: "Default".to_owned(),
            tags: Vec::new(),
            timeout: DEFAULT_TIMEOUT,
        },
    );
    state.suite_by_name.insert("Default".to_owned(), id);
    state.tags.insert(id, Vec::new());
    Ok(id)
}

fn register_test(
    lua: &Lua,
    handle: &StateHandle,
    suite_id: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    ensure_enabled(lua)?;
    let name = a.string(0)?;
    if name.is_empty() {
        return Err(ScriptError(
            "RegisterTest: the test name must not be empty.".to_owned(),
        ));
    }
    let callback = a.function(1)?;
    let options = parse_options(a, 2)?;
    let suite = handle
        .0
        .borrow()
        .suites
        .get(&suite_id)
        .cloned()
        .ok_or_else(|| ScriptError("Unknown test suite".to_owned()))?;
    let timeout = options.timeout.unwrap_or(suite.timeout);
    let mut tags = suite.tags.clone();
    for tag in options.tags {
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    let id = format!("{}/{}", suite.name, name);
    if handle
        .0
        .borrow()
        .cases
        .iter()
        .any(|c| c.suite == suite.name && c.name == name)
    {
        return Err(ScriptError(format!(
            "RegisterTest: duplicate TestId '{id}'"
        )));
    }
    let instance = create_instance(lua, "TestCase", &name)?;
    set_prop(lua, instance, "TestName", Value::String(name.clone()))?;
    set_prop(
        lua,
        instance,
        "SuiteName",
        Value::String(suite.name.clone()),
    )?;
    set_prop(lua, instance, "TestId", Value::String(id.clone()))?;
    set_prop(lua, instance, "TimeoutSec", Value::Float64(timeout))?;
    let count = {
        let mut state = handle.0.borrow_mut();
        state.cases.push(Case {
            instance,
            suite: suite.name,
            name,
            id,
            callback,
            tags: tags.clone(),
            timeout,
        });
        state.tags.insert(instance, tags);
        state.cases.len()
    };
    update_test_count(lua, count)?;
    schedule_registry_changed(lua, handle)?;
    Outcome::ret(lua, push_instance(lua, instance)?)
}

fn register_test_service(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_enabled(lua)?;
    let handle = state(lua)?;
    let suite = default_suite(lua, &handle)?;
    register_test(lua, &handle, suite, a)
}

fn register_suite_test(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let handle = state(lua)?;
    register_test(lua, &handle, this, a)
}

fn list_tests(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ensure_enabled(lua)?;
    let ids: Vec<InstanceId> = state(lua)?
        .0
        .borrow()
        .cases
        .iter()
        .map(|c| c.instance)
        .collect();
    ret_instances(lua, &ids)
}

fn reset_registry(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ensure_enabled(lua)?;
    let handle = state(lua)?;
    if handle.0.borrow().running {
        return Err(ScriptError(
            "TestService:ResetTestRegistry cannot be called while a test run is in progress."
                .to_owned(),
        ));
    }
    {
        let mut state = handle.0.borrow_mut();
        state.cases.clear();
        state.suite_by_name.clear();
    }
    update_test_count(lua, 0)?;
    schedule_registry_changed(lua, &handle)?;
    Outcome::ret(lua, ())
}

fn caller_location(lua: &Lua) -> (Option<String>, i32) {
    crate::runtime::ctx::errors::script_line(lua)
        .map_or((None, 0), |(source, line)| (Some(source), line as i32))
}

fn source_instance(lua: &Lua, source: &str) -> Option<InstanceId> {
    let path = source.strip_prefix('@').unwrap_or(source);
    if path.starts_with('=') || path.starts_with('[') {
        return None;
    }
    with_world(lua, |world| {
        let mut current = world.dom.root();
        for name in path.split('.') {
            current = world.dom.find_first_child(current, name, false)?;
        }
        Some(current)
    })
}

fn check_common(lua: &Lua, this: InstanceId, a: &Args, require: bool) -> ApiResult<Outcome> {
    let method = if require { "Require" } else { "Check" };
    if a.len() < 2 {
        return Err(ScriptError(format!(
            "TestCase:{method} requires an actualValue and an expectedValue."
        )));
    }
    let actual = a.get(0).clone();
    let expected = a.get(1).clone();
    if !matches!(
        a.get(2),
        LuaValue::Nil | LuaValue::String(_) | LuaValue::Integer(_) | LuaValue::Number(_)
    ) {
        return Err(ScriptError(format!(
            "invalid argument #3 to '{method}' (string expected, got {})",
            crate::runtime::ctx::args::type_name(a.get(2))
        )));
    }
    let message = a
        .opt_string(2)?
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "Values are not equal".to_owned());
    let matched = values_equal(lua, &actual, &expected)?;
    let handle = state(lua)?;
    let record = {
        let mut state = handle.0.borrow_mut();
        let Some(current) = state.current.as_mut() else {
            return Outcome::ret(lua, ());
        };
        if current.instance != this {
            return Outcome::ret(lua, ());
        }
        if matched {
            current.passed += 1;
            false
        } else {
            current.failed += 1;
            if require {
                current.require_stopped = true;
            }
            current.failures.len() < MAX_FAILURES
        }
    };
    if record {
        let (source, line) = caller_location(lua);
        let failure = create_instance(lua, "TestFailure", "TestFailure")?;
        set_prop(lua, failure, "Message", Value::String(message.clone()))?;
        set_prop(lua, failure, "Matcher", Value::String("equal".to_owned()))?;
        set_prop(lua, failure, "Line", Value::Int32(line))?;
        set_prop(lua, failure, "StackTrace", Value::String(String::new()))?;
        let actual = lua.create_registry_value(actual)?;
        let expected = lua.create_registry_value(expected)?;
        let source = source.as_deref().and_then(|s| source_instance(lua, s));
        let mut state = handle.0.borrow_mut();
        if let Some(current) = state.current.as_mut() {
            current.failures.push(failure);
            state.failures.insert(
                failure,
                StoredFailure {
                    actual: Some(actual),
                    expected: Some(expected),
                    source,
                },
            );
        }
    }
    if require && !matched {
        return Err(ScriptError(message));
    }
    Outcome::ret(lua, ())
}

fn check(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    check_common(lua, this, a, false)
}

fn require(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    check_common(lua, this, a, true)
}

fn get_tags(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let tags = state(lua)?
        .0
        .borrow()
        .tags
        .get(&this)
        .cloned()
        .unwrap_or_default();
    Outcome::ret(lua, lua.create_sequence_from(tags)?)
}

fn get_tests(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = state(lua)?
        .0
        .borrow()
        .run_tests
        .get(&this)
        .cloned()
        .unwrap_or_default();
    ret_instances(lua, &ids)
}

fn get_failures(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = state(lua)?
        .0
        .borrow()
        .result_failures
        .get(&this)
        .cloned()
        .unwrap_or_default();
    ret_instances(lua, &ids)
}

fn failure_value(lua: &Lua, this: InstanceId, actual: bool) -> ApiResult<Outcome> {
    let value = {
        let handle = state(lua)?;
        let state = handle.0.borrow();
        match state.failures.get(&this).and_then(|f| {
            if actual {
                f.actual.as_ref()
            } else {
                f.expected.as_ref()
            }
        }) {
            Some(key) => Some(lua.registry_value::<LuaValue>(key)?),
            None => None,
        }
    };
    let value = match value {
        Some(value) => Some(
            match display_value(lua, &value, &mut rustc_hash::FxHashSet::default())? {
                Some(shown) => shown,
                None => LuaValue::String(lua.create_string("<table>")?),
            },
        ),
        None => None,
    };
    Outcome::ret(lua, value)
}

fn display_value(
    lua: &Lua,
    value: &LuaValue,
    seen: &mut rustc_hash::FxHashSet<usize>,
) -> ApiResult<Option<LuaValue>> {
    let LuaValue::Table(t) = value else {
        return Ok(Some(match value {
            LuaValue::Thread(_) => LuaValue::Nil,
            other => other.clone(),
        }));
    };
    let pointer = LuaValue::Table(t.clone()).to_pointer() as usize;
    if !seen.insert(pointer) {
        return Ok(None);
    }
    let out = lua.create_table()?;
    let len = t.raw_len();
    if len > 0 {
        for i in 1..=len {
            let item = t.raw_get::<LuaValue>(i).map_err(|e| lua_err(&e))?;
            let Some(item) = display_value(lua, &item, seen)? else {
                return Ok(None);
            };
            out.raw_set(i, item).map_err(|e| lua_err(&e))?;
        }
    } else {
        for entry in t.pairs::<LuaValue, LuaValue>() {
            let (key, item) = entry.map_err(|e| lua_err(&e))?;
            if matches!(key, LuaValue::Boolean(_)) {
                return Ok(None);
            }
            let key = dictionary_key(lua, &key)?;
            let Some(item) = display_value(lua, &item, seen)? else {
                return Ok(None);
            };
            out.raw_set(key, item).map_err(|e| lua_err(&e))?;
        }
    }
    seen.remove(&pointer);
    Ok(Some(LuaValue::Table(out)))
}

fn failure_actual(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    failure_value(lua, this, true)
}

fn failure_expected(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    failure_value(lua, this, false)
}

fn failure_source(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let source = state(lua)?
        .0
        .borrow()
        .failures
        .get(&this)
        .and_then(|f| f.source);
    let source = source.filter(|&id| !with_world(lua, |world| world.dom.is_destroyed(id)));
    crate::api::methods::ret_instance(lua, source)
}

fn failure_context(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, lua.create_table()?)
}

#[derive(Default)]
struct Filter {
    test_id: Option<String>,
    suite: Option<String>,
    name_pattern: Option<String>,
    include_tags: Vec<String>,
}

fn parse_filter(a: &Args) -> ApiResult<Filter> {
    let mut filter = Filter::default();
    match a.get(0) {
        LuaValue::Nil => {}
        LuaValue::Table(t) => {
            for pair in t.pairs::<LuaValue, LuaValue>() {
                let (key, value) = pair.map_err(|e| lua_err(&e))?;
                let LuaValue::String(key) = key else {
                    return Err(ScriptError("filter keys must be strings".to_owned()));
                };
                match key.to_string_lossy().as_str() {
                    "TestId" => filter.test_id = Some(required_string(&value, "TestId")?),
                    "Suite" => filter.suite = Some(required_string(&value, "Suite")?),
                    "NamePattern" => filter.name_pattern = Some(string_of(&value, "NamePattern")?),
                    "IncludeTags" => {
                        const WRONG: &str = "TestService:RunTestsAsync: filter field 'IncludeTags' \
                                             must be an array of strings.";
                        const ENTRY: &str = "TestService:RunTestsAsync: every entry in filter \
                                             'IncludeTags' must be a string.";
                        filter.include_tags = tags_of(&value, WRONG, ENTRY)?;
                        if filter.include_tags.is_empty() {
                            return Err(empty_filter_field("IncludeTags"));
                        }
                    }
                    other => {
                        return Err(ScriptError(format!(
                            "TestService:RunTestsAsync: unknown filter field '{other}'. Valid fields: \
                             Suite, TestId, NamePattern, IncludeTags."
                        )));
                    }
                }
            }
        }
        _ => return Err(a.wrong(0, "table")),
    }
    Ok(filter)
}

fn empty_filter_field(name: &str) -> ScriptError {
    ScriptError(format!(
        "TestService:RunTestsAsync: filter field '{name}' must not be empty."
    ))
}

fn string_of(value: &LuaValue, name: &str) -> ApiResult<String> {
    match value {
        LuaValue::String(s) => Ok(s.to_string_lossy()),
        _ => Err(ScriptError(format!(
            "TestService:RunTestsAsync: filter field '{name}' must be a string."
        ))),
    }
}

fn required_string(value: &LuaValue, name: &str) -> ApiResult<String> {
    let text = string_of(value, name)?;
    if text.is_empty() {
        return Err(empty_filter_field(name));
    }
    Ok(text)
}

fn matches(filter: &Filter, case: &Case) -> bool {
    filter.test_id.as_ref().is_none_or(|id| *id == case.id)
        && filter.suite.as_ref().is_none_or(|s| *s == case.suite)
        && filter
            .name_pattern
            .as_ref()
            .is_none_or(|p| case.name.contains(p.as_str()))
        && (filter.include_tags.is_empty()
            || filter
                .include_tags
                .iter()
                .any(|tag| case.tags.contains(tag)))
}

fn run_tests(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_enabled(lua)?;
    let filter = parse_filter(a)?;
    let handle = state(lua)?;
    if handle.0.borrow().running {
        return Err(ScriptError(
            "TestService:RunTestsAsync request dropped: a test run is already in progress."
                .to_owned(),
        ));
    }
    let selected: Vec<usize> = handle
        .0
        .borrow()
        .cases
        .iter()
        .enumerate()
        .filter(|(_, case)| matches(&filter, case))
        .map(|(index, _)| index)
        .collect();
    let total = selected.len();
    let started = now(lua);
    let result = create_instance(lua, "TestRunResult", "TestRunResult")?;
    {
        let mut state = handle.0.borrow_mut();
        state.running = true;
        state.run = Some(Run {
            result,
            selected,
            results: vec![None; total],
            started,
        });
    }
    let helpers = runner_helpers(lua, &handle)?;
    let runner: Function = lua
        .load(RUNNER)
        .set_name("=[rook] TestService.RunTestsAsync")
        .into_function()?;
    Ok(Outcome::Call(
        runner,
        MultiValue::from_vec(vec![LuaValue::Table(helpers)]),
    ))
}

fn lua_result<T>(result: ApiResult<T>) -> mlua::Result<T> {
    result.map_err(|e| mlua::Error::RuntimeError(e.0))
}

fn missing_run() -> ScriptError {
    ScriptError("No test run is in progress".to_owned())
}

fn runner_helpers(lua: &Lua, handle: &StateHandle) -> ApiResult<Table> {
    let helpers = lua.create_table()?;
    let h = handle.clone();
    helpers.set(
        "case_count",
        lua.create_function({
            let h = h.clone();
            move |_, ()| Ok(h.0.borrow().run.as_ref().map_or(0, |r| r.selected.len()))
        })?,
    )?;
    helpers.set(
        "case_info",
        lua.create_function({
            let h = h.clone();
            move |lua, i: usize| lua_result(case_info(lua, &h, i))
        })?,
    )?;
    helpers.set(
        "begin_case",
        lua.create_function({
            let h = h.clone();
            move |lua, i: usize| {
                let context = lua_result(begin_case(lua, &h, i))?;
                push_instance(lua, context)
            }
        })?,
    )?;
    helpers.set(
        "finish_case",
        lua.create_function({
            let h = h.clone();
            move |lua, (i, ok, error): (usize, bool, LuaValue)| {
                lua_result(finish_case(lua, &h, i, ok, &error))
            }
        })?,
    )?;
    helpers.set(
        "timeout_case",
        lua.create_function({
            let h = h.clone();
            move |lua, i: usize| lua_result(timeout_case(lua, &h, i))
        })?,
    )?;
    helpers.set(
        "finish",
        lua.create_function(move |lua, ()| lua_result(finish(lua, &h)))?,
    )?;
    Ok(helpers)
}

fn case_index(handle: &StateHandle, i: usize) -> ApiResult<usize> {
    let state = handle.0.borrow();
    let run = state.run.as_ref().ok_or_else(missing_run)?;
    run.selected
        .get(i.wrapping_sub(1))
        .copied()
        .ok_or_else(|| ScriptError("Unknown test index".to_owned()))
}

fn case_info(lua: &Lua, handle: &StateHandle, i: usize) -> ApiResult<Table> {
    let index = case_index(handle, i)?;
    let (instance, callback, timeout) = {
        let state = handle.0.borrow();
        let case = &state.cases[index];
        (case.instance, case.callback.clone(), case.timeout)
    };
    let info = lua.create_table()?;
    info.set("instance", push_instance(lua, instance)?)?;
    info.set("callback", callback)?;
    info.set("timeout", timeout)?;
    Ok(info)
}

fn begin_case(lua: &Lua, handle: &StateHandle, i: usize) -> ApiResult<InstanceId> {
    let started = now(lua);
    let index = case_index(handle, i)?;
    let context = create_instance(lua, "TestExecutionContext", "TestExecutionContext")?;
    let mut state = handle.0.borrow_mut();
    let instance = state.cases[index].instance;
    state.current = Some(Current {
        index,
        instance,
        started,
        failures: Vec::new(),
        passed: 0,
        failed: 0,
        require_stopped: false,
        context,
    });
    Ok(context)
}

fn skip_text(reason: Option<&str>) -> String {
    match reason {
        Some(reason) => format!("Test skipped: {reason}"),
        None => "Test skipped".to_owned(),
    }
}

fn skip(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let reason = a.opt_string(0)?;
    let error = ScriptError(skip_text(reason.as_deref()));
    state(lua)?.0.borrow_mut().skips.insert(this, reason);
    Err(error)
}

fn error_text(error: &LuaValue) -> String {
    match error {
        LuaValue::String(s) if !s.as_bytes().is_empty() => s.to_string_lossy(),
        LuaValue::Integer(n) => n.to_string(),
        LuaValue::Number(n) => format_number(*n),
        _ => NO_MESSAGE.to_owned(),
    }
}

fn result_parent(handle: &StateHandle, i: usize) -> ApiResult<(InstanceId, bool)> {
    let state = handle.0.borrow();
    let run = state.run.as_ref().ok_or_else(missing_run)?;
    let done = run
        .results
        .get(i.wrapping_sub(1))
        .is_none_or(Option::is_some);
    Ok((run.result, done))
}

fn finish_case(
    lua: &Lua,
    handle: &StateHandle,
    i: usize,
    ok: bool,
    error: &LuaValue,
) -> ApiResult<()> {
    let (parent, done) = result_parent(handle, i)?;
    if done {
        return Ok(());
    }
    let current = handle.0.borrow_mut().current.take();
    let Some(current) = current else {
        return Ok(());
    };
    let (suite, name, id, tags) = {
        let state = handle.0.borrow();
        let case = &state.cases[current.index];
        (
            case.suite.clone(),
            case.name.clone(),
            case.id.clone(),
            case.tags.clone(),
        )
    };
    let text = if ok { String::new() } else { error_text(error) };
    let ok = ok || text == END_TEST;
    let skip = (handle.0.borrow_mut().skips)
        .remove(&current.context)
        .filter(|reason| ok || text == skip_text(reason.as_deref()));
    let status = if current.failed > 0 || current.require_stopped {
        "Fail"
    } else if skip.is_some() {
        "Skipped"
    } else if ok {
        "Pass"
    } else {
        "Fail"
    };
    let duration = now(lua) - current.started;
    let result = create_result(
        lua,
        status,
        duration,
        &current,
        &suite,
        &name,
        &id,
        if !ok && !current.require_stopped && skip.is_none() {
            &text
        } else {
            ""
        },
    )?;
    if status == "Skipped"
        && let Some(reason) = skip
    {
        set_prop(
            lua,
            result,
            "SkipReason",
            Value::String(reason.unwrap_or_default()),
        )?;
    }
    store_result(handle, i, parent, result, &current, tags);
    Ok(())
}

fn timeout_case(lua: &Lua, handle: &StateHandle, i: usize) -> ApiResult<()> {
    let (parent, done) = result_parent(handle, i)?;
    if done {
        return Ok(());
    }
    let current = handle.0.borrow_mut().current.take();
    let Some(current) = current else {
        return Ok(());
    };
    let (suite, name, id, tags) = {
        let state = handle.0.borrow();
        let case = &state.cases[current.index];
        (
            case.suite.clone(),
            case.name.clone(),
            case.id.clone(),
            case.tags.clone(),
        )
    };
    let duration = now(lua) - current.started;
    let result = create_result(lua, "TimedOut", duration, &current, &suite, &name, &id, "")?;
    store_result(handle, i, parent, result, &current, tags);
    Ok(())
}

#[expect(clippy::too_many_arguments)]
fn create_result(
    lua: &Lua,
    status: &str,
    duration: f64,
    current: &Current,
    suite: &str,
    name: &str,
    id: &str,
    uncaught: &str,
) -> ApiResult<InstanceId> {
    let result = create_instance(lua, "TestResult", name)?;
    set_prop(
        lua,
        result,
        "Status",
        Value::Enum(enum_item("TestCaseStatus", status)),
    )?;
    set_prop(lua, result, "Duration", Value::Float64(duration))?;
    set_prop(lua, result, "FailedChecks", Value::Int32(current.failed))?;
    set_prop(lua, result, "PassedChecks", Value::Int32(current.passed))?;
    set_prop(lua, result, "SuiteName", Value::String(suite.to_owned()))?;
    set_prop(lua, result, "TestName", Value::String(name.to_owned()))?;
    set_prop(lua, result, "TestId", Value::String(id.to_owned()))?;
    set_prop(
        lua,
        result,
        "UncaughtError",
        Value::String(uncaught.to_owned()),
    )?;
    Ok(result)
}

fn store_result(
    handle: &StateHandle,
    i: usize,
    parent: InstanceId,
    result: InstanceId,
    current: &Current,
    tags: Vec<String>,
) {
    let mut state = handle.0.borrow_mut();
    state
        .result_failures
        .insert(result, current.failures.clone());
    state.tags.insert(result, tags);
    state.run_tests.entry(parent).or_default().push(result);
    if let Some(run) = state.run.as_mut() {
        run.results[i - 1] = Some(result);
    }
}

fn str_prop(lua: &Lua, id: InstanceId, name: &str) -> String {
    with_world(lua, |world| {
        world
            .dom
            .str_property(id, name)
            .map(std::borrow::Cow::into_owned)
            .unwrap_or_default()
    })
}

fn enum_prop(lua: &Lua, id: InstanceId, name: &str) -> u32 {
    with_world(lua, |world| world.dom.enum_property(id, name).unwrap_or(0))
}

fn finish(lua: &Lua, handle: &StateHandle) -> ApiResult<mlua::AnyUserData> {
    let (result, results, started) = {
        let state = handle.0.borrow();
        let run = state.run.as_ref().ok_or_else(missing_run)?;
        (run.result, run.results.clone(), run.started)
    };
    let duration = now(lua) - started;
    let pass = enum_item("TestCaseStatus", "Pass");
    let fail = enum_item("TestCaseStatus", "Fail");
    let timed_out = enum_item("TestCaseStatus", "TimedOut");
    let skipped = enum_item("TestCaseStatus", "Skipped");
    let (mut passed, mut failed, mut skipped_count) = (0, 0, 0);
    let mut report = Vec::new();
    for id in results.into_iter().flatten() {
        let status = enum_prop(lua, id, "Status");
        if status == pass {
            passed += 1;
        } else if status == fail || status == timed_out {
            failed += 1;
            let test_id = str_prop(lua, id, "TestId");
            let uncaught = str_prop(lua, id, "UncaughtError");
            let reason = if status == timed_out {
                timeout_text(handle, &test_id)
            } else if !uncaught.is_empty() {
                uncaught
            } else {
                first_failure_message(lua, id)
            };
            report.push((test_id, reason));
        } else if status == skipped {
            skipped_count += 1;
        }
    }
    let total = passed + failed + skipped_count;
    let status = if total == 0 {
        "NoTests"
    } else if failed > 0 {
        "Fail"
    } else if passed > 0 {
        "Pass"
    } else {
        "Skipped"
    };
    let summary = format!(
        "{passed} passed, {failed} failed, {skipped_count} skipped ({total} total) in {:.0}ms",
        duration * 1000.0
    );
    set_prop(
        lua,
        result,
        "Status",
        Value::Enum(enum_item("TestRunStatus", status)),
    )?;
    set_prop(lua, result, "Summary", Value::String(summary.clone()))?;
    set_prop(lua, result, "Total", Value::Int32(total))?;
    set_prop(lua, result, "Passed", Value::Int32(passed))?;
    set_prop(lua, result, "Failed", Value::Int32(failed))?;
    set_prop(lua, result, "Skipped", Value::Int32(skipped_count))?;
    set_prop(lua, result, "Duration", Value::Float64(duration))?;
    with_world(lua, |world| {
        world.push_log(MessageType::Output, summary);
        for (test_id, reason) in report {
            world.push_log(MessageType::Output, format!("{test_id}: {reason}"));
        }
    });
    {
        let mut state = handle.0.borrow_mut();
        state.running = false;
        state.run = None;
        state.skips.clear();
    }
    Ok(push_instance(lua, result)?)
}

fn timeout_text(handle: &StateHandle, test_id: &str) -> String {
    let state = handle.0.borrow();
    let case = state.cases.iter().find(|case| case.id == test_id);
    case.map_or_else(String::new, |case| {
        format!("Test timed out after {} seconds", case.timeout)
    })
}

fn first_failure_message(lua: &Lua, result: InstanceId) -> String {
    let failure = state(lua).ok().and_then(|handle| {
        handle
            .0
            .borrow()
            .result_failures
            .get(&result)?
            .first()
            .copied()
    });
    failure.map_or_else(String::new, |id| str_prop(lua, id, "Message"))
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if let Some(method) = assertions::native(owner, name) {
        return Some(method);
    }
    if let Some(method) = test_case::native(owner, name) {
        return Some(method);
    }
    match (owner, name) {
        ("TestService", "RegisterSuite") => Some(register_suite),
        ("TestService", "RegisterTest") => Some(register_test_service),
        ("TestService", "ListTests") => Some(list_tests),
        ("TestService", "ResetTestRegistry") => Some(reset_registry),
        ("TestService", "RunTestsAsync") => Some(run_tests),
        ("TestSuite", "RegisterTest") => Some(register_suite_test),
        ("TestSuite" | "TestCase" | "TestResult", "GetTestTags") => Some(get_tags),
        ("TestExecutionContext", "Skip") => Some(skip),
        ("TestCase", "Check") => Some(check),
        ("TestCase", "Require") => Some(require),
        ("TestRunResult", "GetTests") => Some(get_tests),
        ("TestResult", "GetFailures") => Some(get_failures),
        ("TestFailure", "GetActual") => Some(failure_actual),
        ("TestFailure", "GetExpected") => Some(failure_expected),
        ("TestFailure", "GetSource") => Some(failure_source),
        ("TestFailure", "GetContext") => Some(failure_context),
        _ => None,
    }
}
