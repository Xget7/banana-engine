use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::script_context;
use crate::runtime::world::World;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum On {
    Neither,
    Server,
    Client,
    Both,
}

impl On {
    fn holds(self, is_client: bool) -> bool {
        match self {
            On::Neither => false,
            On::Server => !is_client,
            On::Client => is_client,
            On::Both => true,
        }
    }
}

struct Hidden {
    name: &'static str,
    hidden: On,
    index_nil: On,
}

const fn row(name: &'static str, hidden: On, index_nil: On) -> Hidden {
    Hidden {
        name,
        hidden,
        index_nil,
    }
}

fn find(name: &str) -> Option<&'static Hidden> {
    HIDDEN
        .binary_search_by_key(&name, |h| h.name)
        .ok()
        .map(|i| &HIDDEN[i])
}

pub(crate) fn hidden(name: &str, is_client: bool) -> bool {
    find(name).is_some_and(|h| h.hidden.holds(is_client))
}

pub(crate) fn reads_nil(name: &str, is_client: bool) -> bool {
    find(name).is_some_and(|h| h.index_nil.holds(is_client))
}

#[rustfmt::skip]
const HIDDEN: &[Hidden] = &[
    row("AccountService", On::Both, On::Neither),
    row("AchievementService", On::Both, On::Client),
    row("ActivityHistoryEventService", On::Both, On::Neither),
    row("AnimatedImageService", On::Both, On::Neither),
    row("AnimationFromVideoCreatorStudioService", On::Both, On::Both),
    row("AnnotationsService", On::Both, On::Neither),
    row("AppAgeSignalsService", On::Both, On::Neither),
    row("AppLifecycleObserverService", On::Both, On::Client),
    row("AppRatingPromptService", On::Both, On::Neither),
    row("AppStorageService", On::Both, On::Both),
    row("AppUpdateService", On::Both, On::Neither),
    row("AssetCounterService", On::Both, On::Neither),
    row("AssetImportService", On::Both, On::Both),
    row("AssetManagerService", On::Both, On::Both),
    row("AssetQualityService", On::Both, On::Both),
    row("AudioFocusService", On::Both, On::Client),
    row("AuroraScriptService", On::Both, On::Neither),
    row("AuroraService", On::Both, On::Neither),
    row("AvatarChatService", On::Both, On::Both),
    row("AvatarImportService", On::Both, On::Neither),
    row("AvatarSettings", On::Both, On::Both),
    row("BackendReplicatedStorage", On::Both, On::Neither),
    row("BackendServerScriptService", On::Both, On::Neither),
    row("BackendServerStorage", On::Both, On::Neither),
    row("BranchService", On::Both, On::Neither),
    row("BugReporterService", On::Both, On::Neither),
    row("CSGDictionaryService", On::Both, On::Both),
    row("CacheableContentProvider", On::Both, On::Neither),
    row("CallingService", On::Both, On::Neither),
    row("CalloutService", On::Both, On::Neither),
    row("ChangeHistoryStreamingService", On::Both, On::Neither),
    row("ClientStorageService", On::Both, On::Neither),
    row("CloudCRUDService", On::Both, On::Neither),
    row("CloudClientService", On::Both, On::Client),
    row("CloudExecutionService", On::Both, On::Neither),
    row("ClusterPacketCache", On::Client, On::Neither),
    row("CollaboratorsService", On::Both, On::Both),
    row("ConfigureServerService", On::Client, On::Neither),
    row("ConnectivityService", On::Both, On::Neither),
    row("CoreGui", On::Both, On::Both),
    row("CorePackages", On::Both, On::Both),
    row("CoreScriptDebuggingManagerHelper", On::Both, On::Neither),
    row("CoreScriptSyncService", On::Both, On::Both),
    row("CreationDBService", On::Both, On::Neither),
    row("CrossDMScriptChangeListener", On::Both, On::Both),
    row("DebugSettings", On::Both, On::Neither),
    row("DebuggablePluginWatcher", On::Both, On::Neither),
    row("DebuggerConnectionManager", On::Both, On::Both),
    row("DebuggerManager", On::Both, On::Both),
    row("DebuggerUIService", On::Both, On::Neither),
    row("DeferredAssetManagerService", On::Both, On::Client),
    row("DesignFoundationsService", On::Both, On::Neither),
    row("DeviceDisplayService", On::Both, On::Neither),
    row("DeviceIdService", On::Both, On::Neither),
    row("DraftsService", On::Both, On::Neither),
    row("DraggerService", On::Both, On::Both),
    row("EditableService", On::Both, On::Both),
    row("EditorSourceService", On::Both, On::Neither),
    row("EventIngestService", On::Both, On::Client),
    row("ExampleV2Service", On::Both, On::Neither),
    row("ExperienceAuthService", On::Both, On::Both),
    row("ExperienceService", On::Both, On::Client),
    row("ExperienceStateCaptureService", On::Both, On::Client),
    row("ExperienceStateRecordingService", On::Both, On::Neither),
    row("ExplorerServiceVisibilityService", On::Both, On::Both),
    row("ExternalIdentityService", On::Both, On::Neither),
    row("FaceAnimatorService", On::Both, On::Client),
    row("FacialAgeEstimationService", On::Both, On::Client),
    row("FacialAnimationRecordingService", On::Both, On::Neither),
    row("FacialAnimationStreamingServiceV2", On::Both, On::Neither),
    row("FileManagerService", On::Both, On::Neither),
    row("FileSyncReplicationService", On::Both, On::Neither),
    row("FlagStandService", On::Both, On::Neither),
    row("FlyweightService", On::Both, On::Neither),
    row("FriendsCallingService", On::Both, On::Neither),
    row("GameSettings", On::Both, On::Neither),
    row("GongService", On::Both, On::Neither),
    row("HSRDataContentProvider", On::Server, On::Neither),
    row("HarmonyService", On::Both, On::Client),
    row("HeatmapQueryService", On::Both, On::Neither),
    row("HeatmapService", On::Both, On::Both),
    row("HiddenPlayerService", On::Both, On::Neither),
    row("Hopper", On::Both, On::Neither),
    row("ILegacyStudioBridge", On::Both, On::Neither),
    row("IXPService", On::Both, On::Both),
    row("ImageScreenCaptureService", On::Both, On::Neither),
    row("InputReplayService", On::Both, On::Neither),
    row("InstanceFileSyncService", On::Both, On::Neither),
    row("IntentService", On::Both, On::Neither),
    row("InternalMessagingService", On::Both, On::Server),
    row("InternalMessagingServiceVerifier", On::Both, On::Neither),
    row("InternalSyncService", On::Both, On::Neither),
    row("LanguageService", On::Both, On::Client),
    row("LegacyStudioBridge", On::Both, On::Both),
    row("LinkingService", On::Both, On::Client),
    row("LiveScriptingService", On::Both, On::Neither),
    row("LiveSyncService", On::Both, On::Neither),
    row("LocalStorageService", On::Both, On::Neither),
    row("LodDataService", On::Both, On::Both),
    row("LogReporterService", On::Both, On::Neither),
    row("LoginService", On::Both, On::Neither),
    row("LuauExpressionService", On::Both, On::Neither),
    row("LuauScriptAnalyzerService", On::Both, On::Both),
    row("MLModelDeliveryService", On::Both, On::Neither),
    row("MaterialGenerationService", On::Both, On::Both),
    row("MeshContentProvider", On::Server, On::Neither),
    row("MessageBusService", On::Both, On::Both),
    row("MetaBreakpointManager", On::Both, On::Neither),
    row("NonReplicatedCSGDictionaryService", On::Both, On::Both),
    row("OmniRecommendationsService", On::Both, On::Neither),
    row("PackageUIService", On::Both, On::Neither),
    row("PartyEmulatorService", On::Both, On::Neither),
    row("PerformanceControlService", On::Both, On::Neither),
    row("PhysicsSettings", On::Both, On::Neither),
    row("PinShortcutService", On::Both, On::Neither),
    row("PlaceAssetIdsService", On::Both, On::Neither),
    row("PlaceStatsService", On::Both, On::Both),
    row("PlatformFriendsService", On::Both, On::Client),
    row("PlatformLibraries", On::Both, On::Both),
    row("PlayerEmulatorService", On::Both, On::Both),
    row("PlayerHydrationService", On::Both, On::Both),
    row("PluginConnectionService", On::Both, On::Both),
    row("PluginGuiService", On::Both, On::Both),
    row("PluginPolicyService", On::Both, On::Neither),
    row("ProceduralBehaviorSchedulerService", On::Both, On::Neither),
    row("ProjectService", On::Both, On::Neither),
    row("RbxAnalyticsService", On::Both, On::Both),
    row("RemoteCursorService", On::Both, On::Neither),
    row("RenderSettings", On::Both, On::Neither),
    row("RibbonNotificationService", On::Both, On::Neither),
    row("RobloxPluginGuiService", On::Both, On::Both),
    row("RobloxReplicatedStorage", On::Both, On::Both),
    row("RobloxServerStorage", On::Both, On::Both),
    row("RolloutValidationService", On::Both, On::Neither),
    row("RomarkRbxAnalyticsService", On::Both, On::Neither),
    row("RomarkService", On::Both, On::Neither),
    row("RuntimeContentService", On::Both, On::Both),
    row("RuntimeScriptService", On::Both, On::Both),
    row("SafetyService", On::Both, On::Both),
    row("ScriptChangeService", On::Both, On::Both),
    row("ScriptCommitService", On::Both, On::Neither),
    row("ScriptEditorService", On::Both, On::Both),
    row("ScriptRegistrationService", On::Both, On::Both),
    row("ScriptScannerService", On::Both, On::Neither),
    row("SessionService", On::Both, On::Client),
    row("SlimAnimationReplicationService", On::Both, On::Both),
    row("SlimDebugSettings", On::Both, On::Neither),
    row("SlimReplicationService", On::Both, On::Both),
    row("SlimService", On::Both, On::Neither),
    row("SmoothVoxelsUpgraderService", On::Both, On::Neither),
    row("SolidModelContentProvider", On::Server, On::Neither),
    row("SoundShimService", On::Both, On::Neither),
    row("StartPageService", On::Both, On::Neither),
    row("StopWatchReporter", On::Both, On::Neither),
    row("StudioAssetService", On::Both, On::Both),
    row("StudioCameraService", On::Both, On::Neither),
    row("StudioCaptureService", On::Both, On::Both),
    row("StudioData", On::Both, On::Both),
    row("StudioDeviceEmulatorService", On::Both, On::Both),
    row("StudioDeviceSimulatorService", On::Both, On::Both),
    row("StudioPublishService", On::Both, On::Both),
    row("StudioSdkService", On::Both, On::Both),
    row("StudioService", On::Both, On::Both),
    row("StudioUserService", On::Both, On::Neither),
    row("StudioWidgetsService", On::Both, On::Both),
    row("SystemThemeService", On::Both, On::Neither),
    row("TeamCreateData", On::Both, On::Neither),
    row("TeamCreatePublishService", On::Both, On::Neither),
    row("TeamCreateService", On::Both, On::Both),
    row("TemporaryCageMeshProvider", On::Both, On::Client),
    row("TemporaryScriptService", On::Both, On::Both),
    row("TestCoordinatorService", On::Both, On::Neither),
    row("TextureGenerationService", On::Both, On::Neither),
    row("ThirdPartyUserService", On::Both, On::Neither),
    row("ToastNotificationService", On::Both, On::Neither),
    row("TracerService", On::Both, On::Neither),
    row("TutorialService", On::Both, On::Both),
    row("UGCAvatarService", On::Both, On::Neither),
    row("UnvalidatedAssetService", On::Both, On::Neither),
    row("VersionControlService", On::Both, On::Neither),
    row("WindowProtocolService", On::Both, On::Neither),
    row("WrapContentProvider", On::Both, On::Neither),
];

pub(crate) fn concealed(lua: &Lua, w: &World, id: InstanceId) -> bool {
    w.dom.parent(id) == Some(w.dom.root())
        && (hidden(w.dom.class_name(id), w.is_client)
            || reads_nil(w.dom.class_name(id), w.is_client))
        && !script_context::may_use_capability(lua)
}

pub(crate) fn visible_match(
    lua: &Lua,
    w: &World,
    parent: InstanceId,
    name: &str,
    recursive: bool,
    found: Option<InstanceId>,
) -> Option<InstanceId> {
    if !found.is_some_and(|id| concealed(lua, w, id)) {
        return found;
    }
    w.dom
        .children(parent)
        .iter()
        .copied()
        .filter(|&child| !concealed(lua, w, child))
        .find_map(|child| {
            if w.dom.name(child) == name {
                Some(child)
            } else if recursive {
                w.dom.find_descendant(child, &|d| w.dom.name(d) == name)
            } else {
                None
            }
        })
}
