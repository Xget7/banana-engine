use rook_dom::{Dom, DomError, InstanceId};

use crate::Role;

#[derive(PartialEq)]
enum On {
    Both,
    Server,
    Client,
}

const SERVICES: &[(&str, On)] = &[
    ("ClusterPacketCache", On::Server),
    ("ConfigureServerService", On::Server),
    ("HSRDataContentProvider", On::Client),
    ("MeshContentProvider", On::Client),
    ("SolidModelContentProvider", On::Client),
];

type Child = (&'static str, &'static [&'static str], &'static str, On);

#[rustfmt::skip]
const CHILDREN: &[Child] = &[
    ("GuiService", &["ScreenshotHud"], "ScreenshotHud", On::Both),
    ("MemStorageService", &["MemStorageConnection"], "MemStorageConnection", On::Both),
    ("Stats", &["PerformanceStats"], "StatsItem", On::Both),
    ("Stats", &["ChangeHistory"], "StatsItem", On::Both),
    ("Stats", &["FrameRateManager"], "StatsItem", On::Client),
    ("Stats", &["Luau"], "StatsItem", On::Both),
    ("Stats", &["Network", "ServerStatsItem", "Data Ping"], "RunningAverageItemInt", On::Both),
    ("Stats", &["Network", "ServerStatsItem", "Sent Data Packets", "New Items Per Sec"], "TotalCountTimeIntervalItem", On::Both),
    ("Stats", &["Network", "ServerStatsItem", "Received Stream Data", "AvgReadTimePerItem"], "RunningAverageItemDouble", On::Client),
    ("Stats", &["Render"], "StatsItem", On::Client),
    ("Stats", &["RenderBreakdown"], "StatsItem", On::Both),
    ("Stats", &["Sound"], "StatsItem", On::Both),
    ("Stats", &["Workspace"], "StatsItem", On::Both),
];

pub(crate) fn provide(dom: &mut Dom, role: Role) -> Result<(), DomError> {
    let here = |on: &On| {
        *on == On::Both
            || *on
                == match role {
                    Role::Server => On::Server,
                    Role::Client => On::Client,
                }
    };
    let root = dom.root();
    for (service, on) in SERVICES {
        if here(on) {
            dom.provide(root, service, service)?;
        }
    }
    for (service, path, class, on) in CHILDREN {
        if !here(on) {
            continue;
        }
        let mut parent: InstanceId = dom.provide(root, service, service)?;
        for (depth, name) in path.iter().enumerate() {
            let leaf = depth + 1 == path.len();
            parent = dom.provide(parent, if leaf { class } else { "StatsItem" }, name)?;
        }
    }
    Ok(())
}
