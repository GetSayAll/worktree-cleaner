//! The shared boundary between cleanup surfaces.
//!
//! A surface is not a row on the worktree page. It has its own records, its own
//! evidence rules, its own plan, its own re-check, and its own executor. This
//! module holds the small common vocabulary that keeps those modules from
//! growing together:
//!
//! - [`SurfaceId`] is the stable wire name of a surface;
//! - [`SurfaceRemoval`] says how something leaves the machine and whether that is
//!   recoverable;
//! - [`SurfaceRecord`] is the small set of fields a safety-evaluated record
//!   exposes to a reader (target, logical size, and safety assessment); a
//!   read-only report without a verdict does not need to implement it;
//! - [`CleanupSurface`] is a shared shape available to a new cleanup surface. It
//!   is deliberately generic over concrete snapshot and plan types so Tauri can
//!   serialize each surface without a shared "record soup". The original project
//!   surfaces and the latest tool-data, Docker, and VM surfaces keep concrete
//!   entry points; the trait is not retrofitted across every module.
//!
//! D33 owns the product rule. This file only makes the boundary checkable.

use serde::{Deserialize, Serialize};

use crate::cleanup::ExecutionOutcome;
use crate::reason::SafetyAssessment;
use crate::{ArtifactRecord, WorktreeRecord};

/// The stable identifier of a cleanup surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SurfaceId {
    Worktrees,
    Artifacts,
    SystemCaches,
    BuildCaches,
    Simulators,
    ToolData,
    Containers,
    VirtualMachines,
}

impl SurfaceId {
    /// The string form used on the wire and in the operation log.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Worktrees => "worktrees",
            Self::Artifacts => "artifacts",
            Self::SystemCaches => "system-caches",
            Self::BuildCaches => "build-caches",
            Self::Simulators => "simulators",
            Self::ToolData => "tool-data",
            Self::Containers => "containers",
            Self::VirtualMachines => "virtual-machines",
        }
    }
}

/// How an item leaves the machine, and what a reader can recover afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceRemoval {
    /// A directory moved to the system Trash / Recycle Bin.
    SystemTrash,
    /// A Git worktree removed through Git's worktree API; the branch ref stays.
    GitWorktreeApi,
    /// A resource owned by a native tool, removed through that tool's API. The
    /// concrete surface must state that the action is permanent.
    NativeToolApi,
}

/// Static information about one surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceInfo {
    pub id: SurfaceId,
    /// The kind of record stored by this surface, e.g. `simulator`.
    pub record: &'static str,
    pub removal: SurfaceRemoval,
    /// False means the surface is a product-plan candidate with no page yet.
    pub implemented: bool,
    /// True means the surface ships as a read-only inventory and has no deletion
    /// entry point. A read-only surface may precede its executor; it can never
    /// expose an execute command.
    pub read_only: bool,
}

/// The surfaces the product knows about, in product-plan order.
pub const SURFACES: [SurfaceInfo; 8] = [
    SurfaceInfo {
        id: SurfaceId::Worktrees,
        record: "worktree",
        removal: SurfaceRemoval::GitWorktreeApi,
        implemented: true,
        read_only: false,
    },
    SurfaceInfo {
        id: SurfaceId::Artifacts,
        record: "artifact",
        removal: SurfaceRemoval::SystemTrash,
        implemented: true,
        read_only: false,
    },
    SurfaceInfo {
        id: SurfaceId::SystemCaches,
        record: "cache",
        removal: SurfaceRemoval::SystemTrash,
        implemented: true,
        read_only: false,
    },
    SurfaceInfo {
        id: SurfaceId::BuildCaches,
        record: "build-cache",
        removal: SurfaceRemoval::SystemTrash,
        implemented: true,
        read_only: false,
    },
    SurfaceInfo {
        id: SurfaceId::Simulators,
        record: "simulator",
        removal: SurfaceRemoval::NativeToolApi,
        implemented: true,
        read_only: false,
    },
    SurfaceInfo {
        id: SurfaceId::ToolData,
        record: "tool-data",
        removal: SurfaceRemoval::SystemTrash,
        implemented: true,
        read_only: false,
    },
    SurfaceInfo {
        id: SurfaceId::Containers,
        record: "container",
        removal: SurfaceRemoval::NativeToolApi,
        implemented: true,
        read_only: false,
    },
    SurfaceInfo {
        id: SurfaceId::VirtualMachines,
        record: "virtual-machine",
        removal: SurfaceRemoval::SystemTrash,
        implemented: true,
        read_only: false,
    },
];

/// The common fields a surface record exposes without leaking its own type.
pub trait SurfaceRecord {
    /// The stable identifier or path a reader sees.
    fn target(&self) -> &str;
    /// Logical bytes measured at scan time; `None` is unmeasurable, never zero.
    fn size_bytes(&self) -> Option<u64>;
    fn safety(&self) -> &SafetyAssessment;
}

impl SurfaceRecord for ArtifactRecord {
    fn target(&self) -> &str {
        &self.path
    }

    fn size_bytes(&self) -> Option<u64> {
        self.size_bytes
    }

    fn safety(&self) -> &SafetyAssessment {
        &self.safety
    }
}

impl SurfaceRecord for WorktreeRecord {
    fn target(&self) -> &str {
        &self.path
    }

    fn size_bytes(&self) -> Option<u64> {
        self.size_bytes
    }

    fn safety(&self) -> &SafetyAssessment {
        &self.safety
    }
}

/// The operations a cleanup surface can expose.
///
/// The associated types keep two surfaces from sharing a plan by accident. A
/// surface that implements this trait is wired to its own IPC command; no generic
/// dispatcher accepts a plan from another surface. Modules that predate the trait,
/// or that need a surface-specific runner, keep concrete entry points and remain
/// separate rows in [`SURFACES`].
pub trait CleanupSurface {
    type Snapshot;
    type Plan;
    type Error;

    const INFO: SurfaceInfo;

    /// Read-only inventory.
    fn scan(&self) -> Result<Self::Snapshot, Self::Error>;

    /// Builds a plan from the current snapshot and the reader's selection.
    fn plan(&self, snapshot: &Self::Snapshot, selected: &[String]) -> Self::Plan;

    /// Re-reads the surface and refuses a plan whose decision facts moved.
    fn recheck(&self, snapshot: &Self::Snapshot, plan: &Self::Plan) -> Result<(), Self::Error>;

    /// Executes a confirmed plan. Implementations remain serial and write the
    /// local operation log through the same `HistoryEntry` record.
    fn execute(
        &self,
        snapshot: &Self::Snapshot,
        plan: &Self::Plan,
    ) -> Result<ExecutionOutcome, Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::{SurfaceId, SurfaceRemoval, SURFACES};
    use std::collections::HashSet;

    #[test]
    fn surface_ids_are_unique_and_have_a_stable_wire_name() {
        let mut seen = HashSet::new();
        for surface in SURFACES {
            assert!(
                seen.insert(surface.id),
                "duplicate surface {:?}",
                surface.id
            );
            assert!(
                !surface.id.as_str().is_empty(),
                "surface {:?} has no wire name",
                surface.id
            );
        }
    }

    #[test]
    fn only_native_surfaces_use_a_native_api() {
        for surface in SURFACES {
            let native = surface.removal == SurfaceRemoval::NativeToolApi;
            assert_eq!(
                native,
                matches!(surface.id, SurfaceId::Simulators | SurfaceId::Containers),
                "surface {:?} has an unexpected removal mechanism",
                surface.id
            );
        }
    }

    #[test]
    fn every_surface_now_has_a_cleanup_path() {
        for surface in SURFACES {
            assert!(surface.implemented, "surface {:?} has no page", surface.id);
            assert!(
                !surface.read_only,
                "surface {:?} still claims to be read-only",
                surface.id
            );
        }
    }
}
