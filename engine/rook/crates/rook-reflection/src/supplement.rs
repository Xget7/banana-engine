use std::sync::LazyLock;

use rbx_types::{
    BrickColor, Color3, Content, Enum, Font, FontStyle, FontWeight, Variant, VariantType, Vector3,
};

use crate::database::ClassFlags;

pub(crate) const ENUMS: [(&str, &[(&str, u32)]); 5] = [
    (
        "AvatarSettingsTouchAndQueryDetectionMode",
        &[("UseParts", 0), ("UseCollider", 1), ("UseHitbox", 2)],
    ),
    (
        "GuiNavigationDirection",
        &[
            ("None", 0),
            ("Up", 1),
            ("Down", 2),
            ("Left", 3),
            ("Right", 4),
            ("Forward", 5),
            ("Backward", 6),
        ],
    ),
    (
        "PlayerDeviceTrustLevel",
        &[
            ("Pending", 0),
            ("Unknown", 1),
            ("None", 2),
            ("Standard", 3),
            ("Full", 4),
        ],
    ),
    ("PlayerPresence", &[("Loading", 0), ("Connected", 1)]),
    (
        "TextChatCommandMatchMode",
        &[("StartsWith", 0), ("Exact", 1), ("WholeWord", 2)],
    ),
];

pub(crate) const ENUM_ITEMS: [(&str, &str, u32); 9] = [
    ("AnimationNodeType", "CompositeNode", 15),
    ("ImageCombineType", "Darken", 8),
    ("ImageCombineType", "Lighten", 9),
    ("ImageCombineType", "Screen", 10),
    ("ImageCombineType", "Overlay", 11),
    ("ImageCombineType", "SoftLight", 12),
    ("ImageCombineType", "HardLight", 13),
    ("ImageCombineType", "Difference", 14),
    ("PartType", "Capsule", 5),
];

pub(crate) const CLASSES: [(&str, ClassFlags); 5] = [
    ("AudioStreamReader", STREAM),
    ("AudioStreamWriter", STREAM),
    ("IntegrityService", SERVICE),
    ("PlaceSettings", SERVICE),
    ("PluginService", SERVICE),
];

const PLAIN: ClassFlags = ClassFlags {
    deprecated: false,
    not_browsable: false,
    not_creatable: false,
    not_replicated: false,
    player_replicated: false,
    service: false,
    settings: false,
    user_settings: false,
};

const STREAM: ClassFlags = ClassFlags {
    not_browsable: true,
    ..PLAIN
};

const SERVICE: ClassFlags = ClassFlags {
    not_creatable: true,
    not_replicated: true,
    service: true,
    ..PLAIN
};

const OVERRIDE_CLASSES: [&str; 4] = [
    "AvatarAccessoryRules",
    "AvatarAnimationRules",
    "AvatarBodyRules",
    "AvatarClothingRules",
];

pub(crate) const OPEN_TO_SCRIPTS: [(&str, &[&str]); 5] = [
    ("Workspace", &["AuthorityMode"]),
    (
        "AnimationPlayer",
        &[
            "AnimationContent",
            "AutoPlay",
            "Enabled",
            "IsPlaying",
            "Loop",
            "Pause",
            "Play",
            "Speed",
            "Stop",
            "TimePosition",
        ],
    ),
    (
        "BaseWrap",
        &[
            "CageMeshContent",
            "CageMeshId",
            "CageOrigin",
            "ImportOrigin",
        ],
    ),
    (
        "WrapLayer",
        &[
            "BindOffset",
            "ReferenceMeshContent",
            "ReferenceMeshId",
            "ReferenceOrigin",
            "TargetShaping",
        ],
    ),
    ("WrapTarget", &["Stiffness"]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Untyped {
    pub class: &'static str,
    pub name: &'static str,
    pub value_type: &'static str,
    pub read_only: bool,
}

const fn untyped(class: &'static str, name: &'static str, value_type: &'static str) -> Untyped {
    Untyped {
        class,
        name,
        value_type,
        read_only: false,
    }
}

pub const UNTYPED_PROPERTIES: [Untyped; 12] = [
    Untyped {
        class: "Capture",
        name: "CaptureTime",
        value_type: "DateTime",
        read_only: true,
    },
    untyped("Path2D", "SelectedControlPointData", "Path2DControlPoint"),
    untyped("Studio", "CommandBarFont", "QFont"),
    untyped("Studio", "DefaultInstancesDir", "QDir"),
    untyped("Studio", "ExternalEditorSelection", "QDir"),
    untyped("Studio", "Font", "QFont"),
    untyped("Studio", "IconOverrideDir", "QDir"),
    untyped("Studio", "LocalAssetsFolder", "QDir"),
    untyped("Studio", "Output Font", "QFont"),
    untyped("Studio", "PluginsDir", "QDir"),
    untyped("TextChatMessage", "Timestamp", "DateTime"),
    Untyped {
        class: "Tween",
        name: "TweenInfo",
        value_type: "TweenInfo",
        read_only: true,
    },
];

pub(crate) const PLUGIN_PROPERTIES: [(&str, &[&str]); 4] = [
    ("Decal", &["MetalnessMap", "NormalMap", "RoughnessMap"]),
    ("Players", &["BanningEnabled", "UseStrafingAnimations"]),
    ("StarterGui", &["VirtualCursorMode"]),
    (
        "Workspace",
        &[
            "NextGenerationPhysicsSolver",
            "PredictiveStreamingMode",
            "StreamOutBehavior",
            "StreamingIntegrityMode",
            "StreamingMinRadius",
            "StreamingTargetRadius",
        ],
    ),
];

pub(crate) const MEMBERS: &str = r#"{
    "AssetService": {
        "functions": [
            {"name": "CreatePlatformContentAsync", "returns": ["g:Variant"]},
            {"name": "GetComposedDecalLayers", "returns": ["g:Array"]}
        ]
    },
    "AnimationPlayer": {
        "functions": [
            {"name": "GetParameter", "params": [["name", "p:string"]], "returns": ["g:Variant"]},
            {"name": "SetParameter", "params": [["name", "p:string"], ["value", "g:Variant"]], "returns": ["p:null"]}
        ],
        "events": [{"name": "Ended"}, {"name": "Stopped"}]
    },
    "AudioStreamReader": {
        "functions": [
            {"name": "GetConnectedWires", "params": [["pin", "p:string"]], "returns": ["d:Instances"]},
            {"name": "GetInputPins", "returns": ["g:Array"]},
            {"name": "GetOutputPins", "returns": ["g:Array"]},
            {"name": "Peek", "params": [["into", "g:Array"]], "returns": ["p:int"]},
            {"name": "Read", "params": [["into", "g:Array"]], "returns": ["p:int"]}
        ],
        "events": [{
            "name": "WiringChanged",
            "params": [["connected", "p:bool"], ["pin", "p:string"], ["wire", "c:Wire"], ["instance", "c:Instance"]]
        }]
    },
    "AudioStreamWriter": {
        "functions": [
            {"name": "GetConnectedWires", "params": [["pin", "p:string"]], "returns": ["d:Instances"]},
            {"name": "GetInputPins", "returns": ["g:Array"]},
            {"name": "GetOutputPins", "returns": ["g:Array"]},
            {"name": "Space", "returns": ["p:int"]},
            {"name": "Write", "params": [["audioBuffer", "g:Array"]], "returns": ["p:int"]}
        ],
        "events": [{
            "name": "WiringChanged",
            "params": [["connected", "p:bool"], ["pin", "p:string"], ["wire", "c:Wire"], ["instance", "c:Instance"]]
        }]
    },
    "GenerationService": {
        "functions": [
            {"name": "GetGenerationBalanceAsync", "returns": ["p:string"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "GetGenerationDetailsAsync", "params": [["modelIds", "g:Array"], ["input", "g:Dictionary"]], "returns": ["p:string"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "GetGenerationModelSchemaAsync", "params": [["modelId", "p:string"]], "returns": ["p:string"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "GetModelGenerationStatus", "params": [["jobIdOrKey", "p:string"]], "returns": ["g:Dictionary"], "capability": "Assistant"},
            {"name": "ListGenerationModelsAsync", "params": [["query", "g:Dictionary"]], "returns": ["p:string"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "LoadModelGenerationResultAsync", "params": [["jobIdOrKey", "p:string"]], "returns": ["c:Instance"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "StartModelGenerationAsync", "params": [["request", "g:Dictionary"]], "returns": ["p:string"], "capability": "Assistant", "tags": ["Yields"]}
        ]
    },
    "GeometryService": {
        "functions": [{
            "name": "SplitApartAsync",
            "params": [["parts", "g:Array"], ["options", "g:Dictionary", "nil"]],
            "returns": ["g:Array"],
            "tags": ["Yields"]
        }]
    },
    "IntegrityService": {
        "callbacks": [
            {"name": "EvaluatePlayerDeviceTrust", "params": [["player", "c:Player"]], "returns": ["g:Variant"]}
        ]
    },
    "PlaceSettings": {
        "functions": [
            {"name": "GetActiveRollouts", "returns": ["g:Array"], "capability": "PluginOrOpenCloud"},
            {"name": "GetRolloutState", "params": [["rolloutName", "p:string"]], "returns": ["g:Variant"], "capability": "PluginOrOpenCloud"},
            {"name": "SetRolloutState", "params": [["rolloutName", "p:string"], ["state", "g:Variant"]], "returns": ["p:null"], "capability": "PluginOrOpenCloud"}
        ]
    },
    "PluginDebugService": {
        "functions": [
            {"name": "DebugPluginAsync", "params": [["pluginId", "p:string"]], "returns": ["p:null"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "DiscardPluginAsync", "params": [["pluginId", "p:string"]], "returns": ["p:null"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "ReloadPluginAsync", "params": [["pluginId", "p:string"]], "returns": ["p:null"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "SavePluginAsync", "params": [["pluginId", "p:string"], ["expectedRevision", "p:string?"]], "returns": ["p:string", "p:string"], "capability": "Assistant", "tags": ["Yields"]}
        ]
    },
    "PluginService": {
        "functions": [
            {"name": "CreatePluginAsync", "params": [["name", "p:string"]], "returns": ["p:string"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "DeleteLocalPluginAsync", "params": [["pluginId", "p:string"], ["expectedRevision", "p:string"]], "returns": ["p:null"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "GetLocalPluginRevisionAsync", "params": [["pluginId", "p:string"]], "returns": ["p:string"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "InstallCloudPluginAsync", "params": [["assetId", "p:int64"]], "returns": ["p:null"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "ListBuiltInPluginsAsync", "returns": ["g:Array"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "ListCloudPluginsAsync", "returns": ["g:Array"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "ListLocalPluginsAsync", "returns": ["g:Array"], "capability": "Assistant", "tags": ["Yields"]},
            {"name": "UninstallCloudPluginAsync", "params": [["pluginId", "p:string"]], "returns": ["p:null"], "capability": "Assistant", "tags": ["Yields"]}
        ]
    },
    "TestExecutionContext": {
        "functions": [{"name": "Skip", "params": [["reason", "p:string", ""]], "returns": ["p:null"]}]
    },
    "VirtualInput": {
        "functions": [{
            "name": "SendTouch",
            "params": [["touchId", "p:int"], ["state", "e:UserInputState"], ["position", "d:Vector2"]],
            "returns": ["p:null"]
        }]
    }
}"#;

static NOT_OVERRIDDEN: Variant = Variant::Int64(-1);
static AUTO_PLAY: Variant = Variant::Bool(true);

const NOT_CLONED: [(&str, &str); 3] = [
    ("AudioDeviceInput", "AccessList"),
    ("AudioPlayer", "IsPlaying"),
    ("AudioPlayer", "IsReady"),
];

pub(crate) fn not_cloned(class: &str, property: &str) -> bool {
    NOT_CLONED.contains(&(class, property))
}

static OBSERVED_DEFAULTS: LazyLock<Vec<(&str, &str, Variant)>> = LazyLock::new(|| {
    let vector = |x, y, z| Variant::Vector3(Vector3::new(x, y, z));
    vec![
        ("PlayerListConfiguration", "Open", Variant::Bool(true)),
        (
            "ScreenshotHud",
            "CloseWhenScreenshotTaken",
            Variant::Bool(true),
        ),
        (
            "ScreenshotHud",
            "ExperienceNameOverlayEnabled",
            Variant::Bool(true),
        ),
        (
            "ScreenshotHud",
            "HideCoreGuiForCaptures",
            Variant::Bool(true),
        ),
        (
            "ScreenshotHud",
            "HidePlayerGuiForCaptures",
            Variant::Bool(true),
        ),
        (
            "ScreenshotHud",
            "OverlayFont",
            Variant::Enum(Enum::from_u32(3)),
        ),
        ("AlignOrientation", "PrimaryAxis", vector(1.0, 0.0, 0.0)),
        ("AlignOrientation", "SecondaryAxis", vector(0.0, 1.0, 0.0)),
        ("Player", "Presence", Variant::Enum(Enum::from_u32(1))),
        (
            "CylindricalConstraint",
            "WorldRotationAxis",
            vector(1.0, 0.0, 0.0),
        ),
        ("BasePart", "Elasticity", Variant::Float32(0.5)),
        ("BasePart", "Friction", Variant::Float32(0.3)),
        ("Terrain", "Decoration", Variant::Bool(false)),
        ("Terrain", "IsSmooth", Variant::Bool(true)),
        ("Workspace", "FilteringEnabled", Variant::Bool(true)),
        (
            "IncrementalPatchBuilder",
            "BuildDebouncePeriod",
            Variant::Float64(0.1),
        ),
        (
            "IncrementalPatchBuilder",
            "SerializePatch",
            Variant::Bool(true),
        ),
        (
            "PlayerGui",
            "ScreenOrientation",
            Variant::Enum(Enum::from_u32(2)),
        ),
        ("Selection", "SelectionThickness", Variant::Float32(0.02)),
        (
            "SelectionBox",
            "SurfaceColor",
            Variant::BrickColor(BrickColor::BrightBlue),
        ),
        (
            "SelectionSphere",
            "SurfaceColor",
            Variant::BrickColor(BrickColor::BrightBlue),
        ),
        (
            "Sparkles",
            "Color",
            Variant::Color3(Color3::new(1.0, 1.0, 1.0)),
        ),
        ("AudioDeviceInput", "Active", Variant::Bool(false)),
        (
            "BubbleChatMessageProperties",
            "FontFace",
            Variant::Font(Font::new(
                "rbxasset://fonts/families/GothamSSm.json",
                FontWeight::Medium,
                FontStyle::Normal,
            )),
        ),
    ]
});

pub(crate) const NOT_CLASSES: [&str; 2] = ["PlayerDataRecord", "PlayerDataRecordConfig"];

pub(crate) const NOT_MEMBERS: [(&str, &str); 2] =
    [("Model", "Scale"), ("Terrain", "MaterialColors")];

pub(crate) const WRITE_CAPABILITIES: [(&str, &[&str], &str); 13] = [
    (
        "Decal",
        &[
            "EmissiveMaskContent",
            "MetalnessMapContent",
            "NormalMapContent",
            "RoughnessMapContent",
        ],
        "PluginOrOpenCloud",
    ),
    (
        "BaseWrap",
        &[
            "CageMeshContent",
            "CageMeshId",
            "CageOrigin",
            "ImportOrigin",
        ],
        "PluginOrOpenCloud",
    ),
    (
        "WrapLayer",
        &[
            "BindOffset",
            "ReferenceMeshContent",
            "ReferenceMeshId",
            "ReferenceOrigin",
        ],
        "PluginOrOpenCloud",
    ),
    ("WrapTarget", &["Stiffness"], "PluginOrOpenCloud"),
    (
        "Terrain",
        &["Decoration", "GrassLength"],
        "PluginOrOpenCloud",
    ),
    ("Workspace", &["AuthorityMode"], "PluginOrOpenCloud"),
    ("Chat", &["LoadDefaultChat"], "PluginOrOpenCloud"),
    (
        "SoundService",
        &["DefaultListenerLocation"],
        "PluginOrOpenCloud",
    ),
    (
        "StarterPlayer",
        &["CreateDefaultPlayerModule"],
        "PluginOrOpenCloud",
    ),
    (
        "TextChatService",
        &[
            "ChatTranslationEnabled",
            "CreateDefaultCommands",
            "CreateDefaultTextChannels",
        ],
        "PluginOrOpenCloud",
    ),
    (
        "VoiceChatService",
        &["DefaultDistanceAttenuation"],
        "PluginOrOpenCloud",
    ),
    ("Player", &["Presence"], "RobloxEngine"),
    ("Humanoid", &["UsesAvatarCollider"], "NotAccessible"),
];

pub(crate) fn pinned_default(class: &str, property: &str) -> Option<&'static Variant> {
    if (class, property) == ("AnimationPlayer", "AutoPlay") {
        return Some(&AUTO_PLAY);
    }
    if let Some((.., default)) = OBSERVED_DEFAULTS
        .iter()
        .find(|(c, p, _)| (*c, *p) == (class, property))
    {
        return Some(default);
    }
    (property.ends_with("Override") && OVERRIDE_CLASSES.contains(&class)).then_some(&NOT_OVERRIDDEN)
}

pub(crate) enum Shape {
    Value(VariantType),
    Enum(&'static str),
    State(VariantType),
    EnumState(&'static str),
    Alias(&'static str),
}

pub(crate) struct Entry {
    pub(crate) class: &'static str,
    pub(crate) name: &'static str,
    pub(crate) shape: Shape,
    pub(crate) default: Option<Variant>,
}

pub(crate) static PROPERTIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let value = |class, name, default: Variant| Entry {
        class,
        name,
        shape: Shape::Value(default.ty()),
        default: Some(default),
    };
    let alias = |name, canonical| Entry {
        class: "AvatarClothingRules",
        name,
        shape: Shape::Alias(canonical),
        default: None,
    };
    vec![
        value("Atmosphere", "StartDistance", Variant::Float32(0.0)),
        value(
            "AvatarAccessoryRules",
            "EnableSpawnEffects",
            Variant::Bool(true),
        ),
        alias("ClassicPantsOverride", "ClassicPantsAccessoryOverride"),
        alias("ClassicShirtOverride", "ClassicShirtsAccessoryOverride"),
        alias("ClassicTShirtOverride", "ClassicTShirtsAccessoryOverride"),
        alias("LeftShoeAccessoryOverride", "LeftShoesAccessoryOverride"),
        alias("RightShoeAccessoryOverride", "RightShoesAccessoryOverride"),
        value(
            "AvatarCollisionRules",
            "BodyPartsCollidableOnDeath",
            Variant::Bool(true),
        ),
        value(
            "AvatarCollisionRules",
            "HitboxSize",
            Variant::Vector3(Vector3::new(2.0, 5.5, 1.0)),
        ),
        Entry {
            class: "AvatarCollisionRules",
            name: "TouchAndQueryDetectionMode",
            shape: Shape::Enum("AvatarSettingsTouchAndQueryDetectionMode"),
            default: Some(Variant::Enum(Enum::from_u32(0))),
        },
        Entry {
            class: "AudioRecorder",
            name: "Layout",
            shape: Shape::Enum("AudioChannelLayout"),
            default: Some(Variant::Enum(Enum::from_u32(1))),
        },
        Entry {
            class: "AudioStreamReader",
            name: "Layout",
            shape: Shape::Enum("AudioChannelLayout"),
            default: Some(Variant::Enum(Enum::from_u32(0))),
        },
        Entry {
            class: "AudioStreamReader",
            name: "SampleFormat",
            shape: Shape::EnumState("AudioSampleFormat"),
            default: Some(Variant::Enum(Enum::from_u32(1))),
        },
        Entry {
            class: "AudioStreamReader",
            name: "SampleRate",
            shape: Shape::State(VariantType::Int32),
            default: Some(Variant::Int32(48_000)),
        },
        Entry {
            class: "AudioStreamReader",
            name: "WindowSize",
            shape: Shape::Enum("AudioWindowSize"),
            default: Some(Variant::Enum(Enum::from_u32(1))),
        },
        Entry {
            class: "AudioStreamWriter",
            name: "Layout",
            shape: Shape::Enum("AudioChannelLayout"),
            default: Some(Variant::Enum(Enum::from_u32(0))),
        },
        Entry {
            class: "AudioStreamWriter",
            name: "SampleFormat",
            shape: Shape::EnumState("AudioSampleFormat"),
            default: Some(Variant::Enum(Enum::from_u32(1))),
        },
        Entry {
            class: "AudioStreamWriter",
            name: "SampleRate",
            shape: Shape::State(VariantType::Int32),
            default: Some(Variant::Int32(48_000)),
        },
        Entry {
            class: "AudioStreamWriter",
            name: "WindowSize",
            shape: Shape::Enum("AudioWindowSize"),
            default: Some(Variant::Enum(Enum::from_u32(1))),
        },
        Entry {
            class: "Humanoid",
            name: "UsesAvatarCollider",
            shape: Shape::State(VariantType::Bool),
            default: Some(Variant::Bool(false)),
        },
        Entry {
            class: "Player",
            name: "DeviceTrustLevel",
            shape: Shape::EnumState("PlayerDeviceTrustLevel"),
            default: Some(Variant::Enum(Enum::from_u32(0))),
        },
        Entry {
            class: "Player",
            name: "Presence",
            shape: Shape::EnumState("PlayerPresence"),
            default: Some(Variant::Enum(Enum::from_u32(0))),
        },
        value("TestResult", "SkipReason", Variant::String(String::new())),
        value("TextChatCommand", "DeliverMessage", Variant::Bool(false)),
        Entry {
            class: "TextChatCommand",
            name: "MatchMode",
            shape: Shape::Enum("TextChatCommandMatchMode"),
            default: Some(Variant::Enum(Enum::from_u32(0))),
        },
        Entry {
            class: "VirtualInput",
            name: "ScreenInsets",
            shape: Shape::Enum("ScreenInsets"),
            default: Some(Variant::Enum(Enum::from_u32(0))),
        },
        Entry {
            class: "Workspace",
            name: "NextGenerationPhysicsSolver",
            shape: Shape::Enum("RolloutState"),
            default: Some(Variant::Enum(Enum::from_u32(0))),
        },
        value(
            "WrapLayer",
            "NonUniformScaleContent",
            Variant::Content(Content::none()),
        ),
        value(
            "WrapLayer",
            "RotateUniformScaleContent",
            Variant::Content(Content::none()),
        ),
        value(
            "WrapLayer",
            "UniformScaleContent",
            Variant::Content(Content::none()),
        ),
    ]
});

#[cfg(test)]
mod tests {
    use rbx_types::Variant;

    use super::{
        CLASSES, ENUM_ITEMS, ENUMS, OVERRIDE_CLASSES, PROPERTIES, Shape, UNTYPED_PROPERTIES,
    };
    use crate::{PropertyKind, database, members, rbx_database};

    #[test]
    fn supplements_resolve_and_stay_newer_than_the_pin() {
        let db = database();
        for (name, items) in ENUMS {
            assert!(!rbx_database().enums.contains_key(name), "{name} is pinned");
            assert_eq!(db.enum_by_name(name).unwrap().items, items);
        }
        for entry in PROPERTIES.iter() {
            let label = format!("{}.{}", entry.class, entry.name);
            let pinned = rbx_database().classes.get(entry.class);
            assert!(
                pinned.is_none_or(|c| !c.properties.contains_key(entry.name)),
                "{label} is pinned"
            );
            let class = db.class_by_name(entry.class).unwrap();
            let property = db.find_property(class.id, entry.name).unwrap();
            assert_eq!(property.owner, class.id, "{label}");
            assert!(class.own_properties.contains(&property.id), "{label}");
            assert!(class.all_properties.contains(&property.id), "{label}");
            match entry.shape {
                Shape::Alias(canonical) => {
                    assert_eq!(property.kind, PropertyKind::Alias { canonical });
                    let target = db.find_canonical_property(class.id, entry.name).unwrap();
                    assert_eq!(
                        (target.name, target.ty),
                        (canonical, property.ty),
                        "{label}"
                    );
                }
                _ => assert_eq!(
                    db.default_value(class.id, property.id),
                    entry.default.as_ref(),
                    "{label}"
                ),
            }
        }
    }

    #[test]
    fn avatar_overrides_default_to_not_overridden() {
        let db = database();
        let mut count = 0;
        for class in OVERRIDE_CLASSES {
            let class = db.class_by_name(class).unwrap();
            for &id in &class.own_properties {
                let property = db.property(id);
                if property.name.ends_with("Override")
                    && matches!(property.kind, PropertyKind::Canonical(_))
                {
                    count += 1;
                    assert_eq!(
                        db.default_value(class.id, id),
                        Some(&Variant::Int64(-1)),
                        "{}.{}",
                        class.name,
                        property.name
                    );
                }
            }
        }
        assert_eq!(count, 36);
    }

    #[test]
    fn supplemented_items_join_their_pinned_enum_in_value_order() {
        let db = database();
        for (owner, name, value) in ENUM_ITEMS {
            let items = &db.enum_by_name(owner).unwrap().items;
            assert!(items.contains(&(name, value)), "{owner}.{name}");
            assert!(items.is_sorted_by_key(|&(_, value)| value), "{owner}");
            let pinned = &rbx_database().enums[owner].items;
            assert!(!pinned.contains_key(name), "{owner}.{name} is pinned");
        }
    }

    #[test]
    fn supplements_keep_pinned_property_ids() {
        let db = database();
        let pinned: usize = rbx_database()
            .classes
            .values()
            .map(|c| c.properties.len())
            .sum();
        for entry in PROPERTIES.iter() {
            let class = db.class_by_name(entry.class).unwrap();
            let id = db.find_property(class.id, entry.name).unwrap().id;
            assert!(id.0 as usize >= pinned, "{}.{}", entry.class, entry.name);
        }
    }

    #[test]
    fn added_classes_come_after_the_pinned_ones() {
        let db = database();
        let pinned = rbx_database().classes.len();
        let archivable = |class: &str| {
            let class = db.class_by_name(class).unwrap();
            let property = db.find_property(class.id, "Archivable").unwrap();
            db.default_value(class.id, property.id)
        };
        for (name, flags) in CLASSES {
            assert!(
                !rbx_database().classes.contains_key(name),
                "{name} is pinned"
            );
            let class = db.class_by_name(name).unwrap();
            assert!(usize::from(class.id.0) >= pinned, "{name}");
            assert_eq!(class.flags, flags, "{name}");
            assert!(db.class_is_a(name, "Instance"), "{name}");
            assert_eq!(archivable(name), archivable("Folder"), "{name}");
            let functions = &members().classes[name].functions;
            assert_eq!(functions.is_empty(), name == "IntegrityService", "{name}");
        }
    }

    #[test]
    fn untyped_properties_are_missing_from_the_database() {
        let db = database();
        for p in UNTYPED_PROPERTIES {
            let class = db.class_by_name(p.class).unwrap();
            assert!(
                db.find_property(class.id, p.name).is_none(),
                "{}.{} is typed",
                p.class,
                p.name
            );
        }
    }
}
