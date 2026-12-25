//! Argument checking with Roblox-style messages.
//!
//! An instance method's arguments are worded by the types the API dump
//! declares (`Argument 1 missing or nil`, `Unable to cast string to int`);
//! library functions and constructors name the argument (`invalid argument
//! #1 to 'new' (number expected, got string)`).

use mlua::{AnyUserData, Function, Lua, MultiValue, UserData, Value as LuaValue};
use rook_dom::InstanceId;
use rook_reflection::members::{Tag, TypeKind, TypeRef};

use crate::api::instance::instance_id;
use crate::runtime::ctx::errors::unable_to_cast;
use crate::runtime::ctx::{ApiResult, ScriptError};
use crate::types::user::LUser;

const MEMBERS_NAMING_THE_CLASS: [(&str, &str); 15] = [
    ("AdService", "ShowRewardedVideoAdAsync"),
    ("AnalyticsService", "GetPlayerSegmentsAsync"),
    ("ConfigService", "GetConfigForPlayerAsync"),
    ("GamePassService", "PlayerHasPass"),
    ("GenerationService", "GenerateMeshAsync"),
    ("Humanoid", "ApplyDescription"),
    ("Humanoid", "ApplyDescriptionAsync"),
    ("Humanoid", "ApplyDescriptionReset"),
    ("Humanoid", "ApplyDescriptionResetAsync"),
    ("MarketplaceService", "GetUserSubscriptionDetailsAsync"),
    (
        "MarketplaceService",
        "GetUserSubscriptionPaymentHistoryAsync",
    ),
    ("MarketplaceService", "PlayerOwnsAsset"),
    ("SocialService", "PromptLinkSharing"),
    ("SocialService", "PromptLinkSharingAsync"),
    ("TeleportService", "PromptExperienceDetailsAsync"),
];

const MEMBERS_CASTING_THEMSELVES: [(&str, &str); 7] = [
    ("AvatarCreationService", "ValidateUGCAccessoryAsync"),
    ("AvatarCreationService", "ValidateUGCBodyPartAsync"),
    ("AvatarCreationService", "ValidateUGCFullBodyAsync"),
    ("GamepadService", "EnableGamepadCursor"),
    ("Humanoid", "AddStatus"),
    ("Humanoid", "HasStatus"),
    ("Humanoid", "RemoveStatus"),
];

fn declared_function(
    owner: &str,
    name: &str,
) -> Option<&'static rook_reflection::members::Function> {
    rook_reflection::members()
        .classes
        .get(owner)?
        .functions
        .iter()
        .find(|f| f.name == name)
}

#[derive(Clone, Copy)]
enum Check {
    String,
    Bool,
    Number,
    User,
    Function,
    Enum(&'static str),
    Object,
    NamedClass(&'static str),
    Present,
}

pub(crate) struct Prepared(Box<[(Check, bool)]>);

impl Prepared {
    pub(crate) fn of(owner: &str, name: &str) -> Option<Self> {
        let function = declared_function(owner, name)?;
        if function.tags.contains(&Tag::CustomLuaState)
            || MEMBERS_CASTING_THEMSELVES.contains(&(owner, name))
        {
            return None;
        }
        let names_class = MEMBERS_NAMING_THE_CLASS.contains(&(owner, name));
        let mut checks = Vec::new();
        for param in &function.params {
            let optional = param.ty.nullable || param.default.is_some();
            let check = match (param.ty.kind, param.ty.name.as_str()) {
                (TypeKind::Class, class) if names_class => Check::NamedClass(class),
                (TypeKind::Class, _) => Check::Object,
                (TypeKind::Enum, name) => Check::Enum(name),
                (_, "string" | "ContentId") => Check::String,
                (_, "bool") => Check::Bool,
                (_, "int" | "int64" | "float" | "double") => Check::Number,
                (_, "User") => Check::User,
                (_, "Function") => Check::Function,
                (_, "Variant" | "Tuple" | "Array" | "Dictionary") => break,
                _ => {
                    if !optional {
                        checks.push((Check::Present, false));
                    }
                    break;
                }
            };
            checks.push((check, optional));
        }
        (!checks.is_empty()).then(|| Self(checks.into()))
    }
}

pub(crate) struct Args {
    vals: Vec<LuaValue>,
    owner: Option<&'static str>,
    /// Name used in messages, for example `new` or `FindFirstChild`.
    name: &'static str,
    /// How many of the call's arguments come before `vals[0]`, so messages
    /// number arguments as the script passed them.
    offset: usize,
}

/// The type name scripts would see from `typeof`.
pub(crate) fn type_name(v: &LuaValue) -> String {
    match v {
        LuaValue::Nil => "nil".into(),
        LuaValue::Boolean(_) => "boolean".into(),
        LuaValue::Integer(_) | LuaValue::Number(_) => "number".into(),
        LuaValue::String(_) => "string".into(),
        LuaValue::Table(_) => "table".into(),
        LuaValue::Function(_) => "function".into(),
        LuaValue::Thread(_) => "thread".into(),
        LuaValue::Vector(_) => "Vector3".into(),
        LuaValue::Buffer(_) => "buffer".into(),
        LuaValue::UserData(ud) => ud
            .metatable()
            .and_then(|mt| mt.get::<String>("__type"))
            .unwrap_or_else(|_| "userdata".into()),
        _ => "userdata".into(),
    }
}

/// What Roblox's reflection calls a value it couldn't cast, in `Unable to
/// cast X to Y`: numbers are `double`, booleans `bool`, functions
/// `Function`, threads `null`, a CFrame `CoordinateFrame`, a table with keys
/// but no first item `Dictionary` and any other `Array`, an EnumItem its
/// enum, anything else its type name. Measured for every kind in
/// `docs/behavior/scripting/argument-casts.md`.
pub(crate) fn cast_name(v: &LuaValue) -> String {
    if is_bare_userdata(v) {
        return "null".into();
    }
    match v {
        LuaValue::Integer(_) | LuaValue::Number(_) => "double".into(),
        LuaValue::Boolean(_) => "bool".into(),
        LuaValue::Function(_) => "Function".into(),
        LuaValue::Thread(_) => "null".into(),
        LuaValue::Table(t) if is_dictionary(t) => "Dictionary".into(),
        LuaValue::Table(_) => "Array".into(),
        LuaValue::UserData(u) => u.borrow::<crate::types::enums::LEnumItem>().map_or_else(
            |_| reflected_name(&type_name(v)).to_owned(),
            |item| item.enum_name().to_owned(),
        ),
        v => type_name(v),
    }
}

pub(crate) fn is_bare_userdata(v: &LuaValue) -> bool {
    !matches!(v, LuaValue::Nil) && type_name(v) == "userdata"
}

fn reflected_name(name: &str) -> &str {
    if name == "CFrame" {
        "CoordinateFrame"
    } else {
        name
    }
}

/// Whether Roblox's reflection reads `t` as a Dictionary rather than an
/// Array: it has keys but no first item.
fn is_dictionary(t: &mlua::Table) -> bool {
    t.raw_get::<LuaValue>(1).is_ok_and(|v| v.is_nil()) && !t.is_empty()
}

/// `v` didn't cast to `target`: `Unable to cast string to int64`.
pub(crate) fn cast_error(v: &LuaValue, target: &str) -> ScriptError {
    ScriptError(unable_to_cast(&cast_name(v), reflected_name(target)))
}

pub(crate) fn string_text(v: &LuaValue) -> String {
    match v {
        LuaValue::Nil | LuaValue::Thread(_) => "nil".into(),
        LuaValue::Boolean(b) => b.to_string(),
        LuaValue::Integer(n) => n.to_string(),
        LuaValue::Number(n) => format_number(*n),
        LuaValue::String(s) => s.to_string_lossy(),
        LuaValue::Table(_) => "{}".into(),
        LuaValue::Function(_) => "function".into(),
        LuaValue::Buffer(b) => format!("buffer {{ Size = {} }}", b.len()),
        LuaValue::Vector(v) => [v.x(), v.y(), v.z()].map(crate::types::fmt_f32).join(", "),
        LuaValue::UserData(u) => {
            if instance_id(u).is_some() {
                return "Instance".into();
            }
            match u.borrow::<crate::types::enums::LEnumItem>() {
                Ok(item) => item.name().to_owned(),
                Err(_) => v.to_string().unwrap_or_else(|_| type_name(v)),
            }
        }
        _ => type_name(v),
    }
}

pub(crate) fn number_of(v: &LuaValue) -> Option<f64> {
    match v {
        LuaValue::Integer(i) => Some(*i as f64),
        LuaValue::Number(n) => Some(*n),
        // Lua's string-to-number coercion, hex included.
        LuaValue::String(s) => {
            let s = s.to_str().ok()?;
            let s = s.trim();
            match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                Some(hex) => u64::from_str_radix(hex, 16).ok().map(|n| n as f64),
                None => s.parse().ok(),
            }
        }
        _ => None,
    }
}

/// A number argument of a datatype constructor, read as Roblox reads
/// them: a number, or a string that reads as one; anything else, nil or
/// missing included, is 0. Measured: `Color3.new('New Yeller')` is black
/// and `Vector3.new(true, 2, 3)` is (0, 2, 3), where methods such as
/// `CFrame.Angles` or `Color3:Lerp` error.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Num(pub f64);

impl Num {
    pub(crate) fn f32(self) -> f32 {
        self.0 as f32
    }
}

impl mlua::FromLua for Num {
    fn from_lua(value: LuaValue, _: &Lua) -> mlua::Result<Self> {
        Ok(Self(number_of(&value).unwrap_or(0.0)))
    }
}

impl Args {
    pub(crate) fn values(&self) -> &[LuaValue] {
        &self.vals
    }

    pub(crate) fn new(args: MultiValue, name: &'static str) -> Self {
        Self {
            vals: args.into_vec(),
            owner: None,
            name,
            offset: 0,
        }
    }

    /// The arguments from `from` on, still numbered as in the whole call
    /// (`CollectionService:AddTag(nil)` is `Argument 2 missing or nil`,
    /// measured).
    pub(crate) fn shifted(&self, from: usize) -> Self {
        Self {
            vals: self.rest(from),
            owner: self.owner,
            name: self.name,
            offset: self.offset + from,
        }
    }

    /// For methods: take `self` as an instance.
    pub(crate) fn method(
        args: MultiValue,
        owner: &'static str,
        name: &'static str,
    ) -> ApiResult<(InstanceId, Self)> {
        let mut vals = args.into_vec();
        let this = match vals.first() {
            Some(LuaValue::UserData(ud)) => instance_id(ud),
            _ => None,
        };
        let Some(this) = this else {
            return Err(ScriptError(format!(
                "Expected ':' not '.' calling member function {name}"
            )));
        };
        vals.remove(0);
        Ok((this, Self::declared_by(vals, owner, name)?))
    }

    pub(crate) fn declared_by(
        vals: Vec<LuaValue>,
        owner: &'static str,
        name: &'static str,
    ) -> ApiResult<Self> {
        let args = Self {
            vals,
            owner: Some(owner),
            name,
            offset: 0,
        };
        args.check_table_kinds()?;
        Ok(args)
    }

    fn check_table_kinds(&self) -> ApiResult<()> {
        for (i, v) in self.vals.iter().enumerate() {
            let LuaValue::Table(t) = v else { continue };
            let Some(function) = self.function_declared() else {
                return Ok(());
            };
            if function.tags.contains(&Tag::CustomLuaState) {
                return Ok(());
            }
            let Some(param) = function.params.get(self.offset + i) else {
                continue;
            };
            let target = param.ty.name.as_str();
            if matches!(target, "Array" | "Dictionary") && !t.is_empty() && cast_name(v) != target {
                return Err(cast_error(v, target));
            }
        }
        Ok(())
    }

    pub(crate) fn get(&self, i: usize) -> &LuaValue {
        self.vals.get(i).unwrap_or(&LuaValue::Nil)
    }

    /// How many arguments were passed, explicit nils included.
    pub(crate) fn len(&self) -> usize {
        self.vals.len()
    }

    pub(crate) fn rest(&self, from: usize) -> Vec<LuaValue> {
        self.vals.get(from..).map(<[_]>::to_vec).unwrap_or_default()
    }

    pub(crate) fn missing(&self, i: usize) -> ScriptError {
        ScriptError(format!("Argument {} missing or nil", self.offset + i + 1))
    }

    pub(crate) fn member(&self) -> (&'static str, &'static str) {
        (self.owner.unwrap_or_default(), self.name)
    }

    pub(crate) fn check_prepared(&self, lua: &Lua, prepared: &Prepared) -> ApiResult<()> {
        for (i, &(check, optional)) in prepared.0.iter().enumerate() {
            let v = self.get(i);
            if optional && v.is_nil() {
                continue;
            }
            match (check, v) {
                (Check::String, LuaValue::String(_))
                | (Check::Bool, LuaValue::Boolean(_))
                | (Check::Number | Check::User, LuaValue::Integer(_) | LuaValue::Number(_))
                | (Check::Function, LuaValue::Function(_)) => {}
                (Check::Function, LuaValue::Thread(_)) => break,
                (Check::Function, v) if type_name(v) == "userdata" => {}
                (Check::String, _) => drop(self.string(i)?),
                (Check::Bool, _) => drop(self.required_bool(i)?),
                (Check::Number, _) => drop(self.number(i)?),
                (Check::User, _) => drop(self.user_id(i)?),
                (Check::Function, _) => drop(self.function(i)?),
                (Check::Enum(name), _) => drop(self.enum_value(lua, i, name)?),
                (Check::Object, _) => drop(self.object(i)?),
                (Check::NamedClass(class), _) => self.check_class(lua, i, class)?,
                (Check::Present, _) if i >= self.len() => return Err(self.missing(i)),
                (Check::Present, _) => {}
            }
        }
        Ok(())
    }

    pub(crate) fn check_declared(&self, lua: &Lua) -> ApiResult<()> {
        let Some(function) = self.function_declared() else {
            return Ok(());
        };
        for (i, param) in function.params.iter().skip(self.offset).enumerate() {
            let ty = &param.ty;
            let v = self.get(i);
            let teleport_data = ty.name == "Variant" && self.owner == Some("TeleportService");
            if v.is_nil() && (ty.nullable || param.default.is_some() || teleport_data) {
                continue;
            }
            match (ty.kind, ty.name.as_str()) {
                (TypeKind::Class, class) => self.check_class(lua, i, class)?,
                (TypeKind::Enum, name) => drop(self.enum_value(lua, i, name)?),
                (_, "string" | "ContentId") => drop(self.string(i)?),
                (_, "bool") => drop(self.required_bool(i)?),
                (_, "int" | "int64" | "float" | "double") => drop(self.number(i)?),
                (_, "User") => drop(self.user_id(i)?),
                (_, "Function") => drop(self.function(i)?),
                (_, "Instances") => drop(self.instances(i)?),
                (_, "Variant" | "Tuple") if i < self.len() => {}
                (_, "Tuple") => {}
                (_, name) if cast_name(v) == reflected_name(name) => {}
                (_, "Array" | "Dictionary") if matches!(v, LuaValue::Table(_)) => {}
                (_, name) => return Err(self.cast_error(i, name)),
            }
        }
        Ok(())
    }

    fn check_class(&self, lua: &Lua, i: usize, class: &str) -> ApiResult<()> {
        let id = self.object(i)?;
        match self.class_refusal(i) {
            Some(refusal)
                if !id.is_some_and(|id| {
                    crate::runtime::ctx::with_world(lua, |w| w.dom.is_a(id, class))
                }) =>
            {
                Err(refusal)
            }
            _ => Ok(()),
        }
    }

    fn class_refusal(&self, i: usize) -> Option<ScriptError> {
        if !MEMBERS_NAMING_THE_CLASS.contains(&self.member()) || self.get(i).is_nil() {
            return None;
        }
        let class = &self.declared(i)?.name;
        Some(ScriptError(format!(
            "Argument {} is invalid: expected '{class}' instance type",
            self.offset + i + 1
        )))
    }

    pub(crate) fn user_id(&self, i: usize) -> ApiResult<i64> {
        match self.get(i) {
            LuaValue::UserData(ud) if ud.is::<LUser>() => Ok(ud.borrow::<LUser>()?.id()),
            _ => Ok(self.number(i)? as i64),
        }
    }

    fn function_declared(&self) -> Option<&'static rook_reflection::members::Function> {
        declared_function(self.owner?, self.name)
    }

    fn declared(&self, i: usize) -> Option<&'static TypeRef> {
        Some(&self.function_declared()?.params.get(self.offset + i)?.ty)
    }

    fn declares(&self, i: usize, types: &[&str]) -> bool {
        self.declared(i)
            .is_some_and(|ty| types.contains(&ty.name.as_str()))
    }

    fn uncast(&self, i: usize) -> Option<ScriptError> {
        let ty = self.declared(i)?;
        let v = self.get(i);
        let left_out = i >= self.len();
        match (ty.kind, ty.name.as_str(), v) {
            (_, "Instances", LuaValue::Table(_)) => None,
            (_, "Instances", _) if !left_out => Some(ScriptError(format!(
                "Expected table argument, got {}",
                luau_type(v)
            ))),
            (_, _, LuaValue::Nil) => Some(self.missing(i)),
            (TypeKind::Class, ..) => {
                let given = matches!(v, LuaValue::UserData(ud) if instance_id(ud).is_some());
                (!given).then(cast_to_object)
            }
            (_, "string" | "Variant" | "Tuple", _) => None,
            (_, target, _) => {
                (cast_name(v) != reflected_name(target)).then(|| cast_error(v, target))
            }
        }
    }

    pub(crate) fn wrong(&self, i: usize, expected: &str) -> ScriptError {
        self.uncast(i).unwrap_or_else(|| {
            ScriptError(format!(
                "invalid argument #{} to '{}' ({expected} expected, got {})",
                self.offset + i + 1,
                self.name,
                type_name(self.get(i))
            ))
        })
    }

    /// Roblox's reflection's message for argument `i`, which isn't a `to`:
    /// `Argument 1 missing or nil` for nil, else `Unable to cast string to
    /// int`.
    pub(crate) fn cast_error(&self, i: usize, to: &str) -> ScriptError {
        match self.get(i) {
            LuaValue::Nil => self.missing(i),
            v => cast_error(v, to),
        }
    }

    pub(crate) fn number(&self, i: usize) -> ApiResult<f64> {
        self.opt_number(i)?.ok_or_else(|| self.missing(i))
    }

    pub(crate) fn opt_number(&self, i: usize) -> ApiResult<Option<f64>> {
        match self.get(i) {
            LuaValue::Nil => Ok(None),
            LuaValue::Boolean(b)
                if self.declares(i, &["int", "int64", "float", "double", "User"]) =>
            {
                Ok(Some(f64::from(*b)))
            }
            v => number_of(v)
                .map(Some)
                .ok_or_else(|| self.wrong(i, "number")),
        }
    }

    pub(crate) fn number_or(&self, i: usize, default: f64) -> ApiResult<f64> {
        Ok(self.opt_number(i)?.unwrap_or(default))
    }

    /// An item of the enum called `enum_name`, as an EnumItem, its number
    /// or its name, giving its value. Measured on
    /// `Players:GetUserThumbnailAsync`: a number that is no item is
    /// `Unable to cast double to ThumbnailSize`, another enum's item
    /// `Unable to cast Material to ThumbnailType`.
    pub(crate) fn enum_value(&self, lua: &Lua, i: usize, enum_name: &str) -> ApiResult<u32> {
        crate::types::enums::item_value(lua, self.get(i), enum_name)
            .ok_or_else(|| self.cast_error(i, enum_name))
    }

    pub(crate) fn string(&self, i: usize) -> ApiResult<String> {
        self.opt_string(i)?.ok_or_else(|| self.missing(i))
    }

    pub(crate) fn opt_string(&self, i: usize) -> ApiResult<Option<String>> {
        match self.get(i) {
            LuaValue::Nil => Ok(None),
            LuaValue::String(s) => Ok(Some(s.to_string_lossy())),
            _ if self.declares(i, &["ContentId"]) => Err(self.wrong(i, "string")),
            v @ (LuaValue::Integer(_) | LuaValue::Number(_)) => Ok(Some(string_text(v))),
            v if self.declares(i, &["string"]) => Ok(Some(string_text(v))),
            _ => Err(self.wrong(i, "string")),
        }
    }

    pub(crate) fn string_bytes(&self, i: usize) -> ApiResult<Vec<u8>> {
        match self.get(i) {
            LuaValue::String(s) => Ok(s.as_bytes().to_vec()),
            _ => self.string(i).map(String::into_bytes),
        }
    }

    /// A `buffer` parameter: anything else is missing (measured on
    /// `EncodingService:Base64Encode`).
    pub(crate) fn buffer(&self, i: usize) -> ApiResult<Vec<u8>> {
        match self.get(i) {
            LuaValue::Buffer(b) => Ok(b.to_vec()),
            _ => Err(self.missing(i)),
        }
    }

    /// Lua truthiness, as Roblox uses for optional boolean arguments.
    pub(crate) fn truthy(&self, i: usize) -> bool {
        !matches!(self.get(i), LuaValue::Nil | LuaValue::Boolean(false))
    }

    /// A `bool` parameter as Roblox casts it: `default` when nil or left
    /// out, a boolean as itself, a number (measured on
    /// `HumanoidDescription:GetAccessories(1)`) or a boolean's name, `True`
    /// included, anything else `Unable to cast string to bool` (measured on
    /// `HttpService:GenerateGUID("x")`).
    pub(crate) fn bool_or(&self, i: usize, default: bool) -> ApiResult<bool> {
        match self.get(i) {
            LuaValue::Nil => Ok(default),
            LuaValue::Boolean(b) => Ok(*b),
            LuaValue::Integer(n) => Ok(*n != 0),
            LuaValue::Number(n) => Ok(*n != 0.0),
            LuaValue::String(s) if s.as_bytes().eq_ignore_ascii_case(b"true") => Ok(true),
            LuaValue::String(s) if s.as_bytes().eq_ignore_ascii_case(b"false") => Ok(false),
            v => Err(cast_error(v, "bool")),
        }
    }

    pub(crate) fn required_bool(&self, i: usize) -> ApiResult<bool> {
        match self.get(i) {
            LuaValue::Nil => Err(self.missing(i)),
            _ => self.bool_or(i, false),
        }
    }

    /// An `Object` parameter as Roblox casts it: a missing argument errors,
    /// an explicit `nil` is the null object (`None`), anything but an
    /// Instance doesn't cast. Measured: `Debris:AddItem(nil)` and
    /// `workspace:IsDescendantOf(nil)` run, `Debris:AddItem()` is
    /// `Argument 1 missing or nil`. What null means is each method's own.
    pub(crate) fn object(&self, i: usize) -> ApiResult<Option<InstanceId>> {
        if i >= self.len() {
            return Err(self.missing(i));
        }
        self.opt_instance(i)
    }

    /// An `Object` parameter the method then checks is a `class`: null and
    /// other classes are both `None`, as Roblox gives them the same
    /// message (`Parameter 1 must be BasePart in SetPartCollisionGroup.`).
    pub(crate) fn object_of(
        &self,
        lua: &Lua,
        i: usize,
        class: &str,
    ) -> ApiResult<Option<InstanceId>> {
        Ok(self
            .object(i)?
            .filter(|&id| crate::runtime::ctx::with_world(lua, |w| w.dom.is_a(id, class))))
    }

    /// An instance the method requires, for methods whose own check turns
    /// null away as missing (`Humanoid:ApplyDescription(nil)` is
    /// `Argument 1 missing or nil`, measured).
    pub(crate) fn instance(&self, i: usize) -> ApiResult<InstanceId> {
        self.opt_instance(i)?.ok_or_else(|| self.missing(i))
    }

    /// An optional instance: missing and `nil` are both `None`.
    pub(crate) fn opt_instance(&self, i: usize) -> ApiResult<Option<InstanceId>> {
        match self.get(i) {
            LuaValue::Nil => Ok(None),
            LuaValue::Thread(_) if self.owner.is_some() => Ok(None),
            v if is_bare_userdata(v) => self.class_refusal(i).map_or(Ok(None), Err),
            LuaValue::UserData(ud) => instance_id(ud).map(Some).ok_or_else(cast_to_object),
            _ => Err(cast_to_object()),
        }
    }

    /// An array of instances (`Instances` in the API dump).
    pub(crate) fn instances(&self, i: usize) -> ApiResult<Vec<InstanceId>> {
        let LuaValue::Table(t) = self.get(i) else {
            return Err(self.wrong(i, "table"));
        };
        t.sequence_values::<LuaValue>()
            .map(|v| match v? {
                LuaValue::UserData(ud) => instance_id(&ud).ok_or_else(cast_to_object),
                _ => Err(cast_to_object()),
            })
            .collect()
    }

    pub(crate) fn function(&self, i: usize) -> ApiResult<Function> {
        self.nullable_function(i)?.ok_or_else(|| self.missing(i))
    }

    pub(crate) fn nullable_function(&self, i: usize) -> ApiResult<Option<Function>> {
        match self.get(i) {
            LuaValue::Function(f) => Ok(Some(f.clone())),
            LuaValue::Nil => Err(self.missing(i)),
            LuaValue::Thread(_) if self.owner.is_some() => Ok(None),
            v if self.owner.is_some() => Err(cast_error(v, "Function")),
            _ => Err(self.wrong(i, "function")),
        }
    }

    pub(crate) fn userdata<T: UserData + Clone + 'static>(
        &self,
        i: usize,
        expected: &str,
    ) -> ApiResult<T> {
        self.opt_userdata(i, expected)?
            .ok_or_else(|| self.missing(i))
    }

    pub(crate) fn opt_userdata<T: UserData + Clone + 'static>(
        &self,
        i: usize,
        expected: &str,
    ) -> ApiResult<Option<T>> {
        match self.get(i) {
            LuaValue::Nil => Ok(None),
            LuaValue::UserData(ud) => borrow_clone::<T>(ud)
                .map(Some)
                .ok_or_else(|| self.wrong(i, expected)),
            _ => Err(self.wrong(i, expected)),
        }
    }

    pub(crate) fn vector3(&self, i: usize) -> ApiResult<rook_types::Vector3> {
        match self.get(i) {
            LuaValue::Vector(v) => Ok(crate::runtime::ctx::convert::from_lua_vector(*v)),
            LuaValue::Nil => Err(self.missing(i)),
            _ => Err(self.wrong(i, "Vector3")),
        }
    }
}

fn luau_type(v: &LuaValue) -> String {
    match v {
        LuaValue::Vector(_) => "vector".into(),
        LuaValue::UserData(_) => "userdata".into(),
        v => type_name(v),
    }
}

fn cast_to_object() -> ScriptError {
    ScriptError("Unable to cast value to Object".into())
}

pub(crate) fn borrow_clone<T: UserData + Clone + 'static>(ud: &AnyUserData) -> Option<T> {
    ud.borrow::<T>().ok().map(|v| v.clone())
}

/// Format a number the way Luau's `tostring` does.
pub(crate) fn format_number(n: f64) -> String {
    if n.is_nan() {
        return "nan".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if n == n.trunc() && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }
    // Luau prints the shortest representation that round-trips.
    let s = format!("{n}");
    if s.len() > 20 { format!("{n:e}") } else { s }
}

/// Convert anything to a string the way Luau's `tostring` would, for
/// values that don't need metamethods.
pub(crate) fn display_value(lua: &Lua, v: &LuaValue) -> String {
    let tostring: mlua::Result<Function> = lua.globals().get("tostring");
    match tostring.and_then(|f| f.call::<mlua::LuaString>(v.clone())) {
        Ok(s) => s.to_string_lossy(),
        Err(_) => type_name(v),
    }
}
