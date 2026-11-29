//! Virtual-machine inventory and its explicitly confirmed Trash path.
//!
//! The reader selects a folder that holds virtual machines. The inventory lists
//! its immediate children whose names carry a known VM-bundle or disk-image
//! extension, measures their logical size, and reports the newest modification
//! time. It does not open a disk, mount a VM, or read a hypervisor's private
//! layout.
//!
//! A VM is not a cache. Even a stopped machine can hold a system disk, snapshots,
//! or data that exists nowhere else. Cleanup therefore has no default selection:
//! the reader chooses an exact item, confirms that the machine is shut down, and
//! the item moves to the system Trash after a fresh metadata re-check. Recognising
//! a file extension describes an item; it never selects it.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::artifact::measure_dir;
use crate::cleanup::{move_to_trash, ExecuteOptions, ExecutionOutcome};
use crate::log;
use crate::path::{expand_tilde, host_path, validate_path_for_deletion, DeletionContext};
use crate::surface::SurfaceId;
use crate::timefmt::format_rfc3339;
use crate::{DetailArg, DetailCode, ExecutionResult, HistoryAction, HistoryEntry, ResultEntry};

/// Contract version of the virtual-machine inventory. Separate from every other
/// surface.
pub const VM_SCHEMA_VERSION: u32 = 1;

/// What kind of VM item an immediate child is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VirtualMachineKind {
    /// A directory bundle such as UTM, VMware, or Parallels.
    Bundle,
    /// A disk-image file such as QCOW2, VMDK, VDI, VHDX, or ISO.
    DiskImage,
}

/// One immediate child of the selected VM directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualMachineRecord {
    pub path: String,
    pub name: String,
    pub kind: VirtualMachineKind,
    /// The lower-case extension that identified this item, e.g. `utm` or `qcow2`.
    pub format: String,
    /// Logical bytes measured at scan time; `None` = unmeasurable.
    pub size_bytes: Option<u64>,
    pub file_count: u64,
    pub last_updated_at: Option<String>,
}

/// The virtual-machine inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualMachineSnapshot {
    pub schema_version: u32,
    pub surface: SurfaceId,
    pub root: String,
    pub scanned_at: String,
    pub records: Vec<VirtualMachineRecord>,
    pub warnings: Vec<String>,
}

/// One VM bundle or disk image selected for the system Trash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualMachineDeletion {
    pub path: String,
    pub name: String,
    pub kind: VirtualMachineKind,
    pub format: String,
    pub size_bytes: Option<u64>,
    pub file_count: u64,
    pub last_updated_at: Option<String>,
}

/// A VM cleanup plan. It is separate from `CleanupPlan` and every other surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualMachinePlan {
    pub deletions: Vec<VirtualMachineDeletion>,
    pub total_bytes: u64,
    pub total_bytes_unknown: u32,
    pub blockers: Vec<String>,
    /// A non-empty plan requires the reader to confirm that every selected VM is
    /// shut down; the inventory cannot observe a hypervisor process.
    pub ack_reasons: Vec<String>,
}

/// Injection points for one VM scan.
#[derive(Debug, Clone)]
pub struct VirtualMachineScanOptions {
    pub per_dir_timeout: Duration,
}

impl Default for VirtualMachineScanOptions {
    fn default() -> Self {
        Self {
            per_dir_timeout: Duration::from_mins(5),
        }
    }
}

/// Builds a plan from explicitly selected inventory paths.
pub fn plan_virtual_machines(
    snapshot: &VirtualMachineSnapshot,
    selected: &[String],
) -> VirtualMachinePlan {
    let mut deletions = Vec::new();
    let mut blockers = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for path in selected {
        if !seen.insert(path.as_str()) {
            continue;
        }
        let Some(record) = snapshot.records.iter().find(|record| record.path == *path) else {
            blockers.push(format!("{path} is no longer in the VM inventory"));
            continue;
        };
        deletions.push(VirtualMachineDeletion {
            path: record.path.clone(),
            name: record.name.clone(),
            kind: record.kind,
            format: record.format.clone(),
            size_bytes: record.size_bytes,
            file_count: record.file_count,
            last_updated_at: record.last_updated_at.clone(),
        });
    }
    let total_bytes = deletions.iter().filter_map(|item| item.size_bytes).sum();
    let total_bytes_unknown = deletions
        .iter()
        .filter(|item| item.size_bytes.is_none())
        .count()
        .try_into()
        .unwrap_or(u32::MAX);
    let ack_reasons = if deletions.is_empty() {
        Vec::new()
    } else {
        vec!["shutdown_not_verified".to_string()]
    };
    VirtualMachinePlan {
        deletions,
        total_bytes,
        total_bytes_unknown,
        blockers,
        ack_reasons,
    }
}

/// Re-reads the selected folder and refuses a plan whose metadata moved.
pub fn recheck_virtual_machine_plan(
    plan: &VirtualMachinePlan,
    snapshot: &VirtualMachineSnapshot,
    options: &VirtualMachineScanOptions,
) -> Result<(), String> {
    let current = scan_virtual_machines(Path::new(&snapshot.root), options)?;
    for item in &plan.deletions {
        let Some(record) = current
            .records
            .iter()
            .find(|record| record.path == item.path)
        else {
            return Err(format!("{} is no longer in the VM inventory", item.name));
        };
        if record.kind != item.kind
            || record.format != item.format
            || record.size_bytes != item.size_bytes
            || record.file_count != item.file_count
            || record.last_updated_at != item.last_updated_at
        {
            return Err(format!("{} changed since the plan was made", item.name));
        }
    }
    Ok(())
}

/// The Trash boundary, so tests do not touch the user's Trash.
pub trait VirtualMachineTrash {
    fn trash(&self, path: &str) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessVirtualMachineTrash;

impl VirtualMachineTrash for ProcessVirtualMachineTrash {
    fn trash(&self, path: &str) -> Result<(), String> {
        move_to_trash(path).map_err(|error| error.to_string())
    }
}

/// Moves selected VM items to the system Trash after a fresh re-check.
pub fn execute_virtual_machine_plan(
    plan: &VirtualMachinePlan,
    snapshot: &VirtualMachineSnapshot,
    opts: &ExecuteOptions,
) -> Result<ExecutionOutcome, String> {
    execute_virtual_machine_plan_with(plan, snapshot, opts, &ProcessVirtualMachineTrash)
}

/// The injectable form of [`execute_virtual_machine_plan`].
pub fn execute_virtual_machine_plan_with<T: VirtualMachineTrash>(
    plan: &VirtualMachinePlan,
    snapshot: &VirtualMachineSnapshot,
    opts: &ExecuteOptions,
    trash: &T,
) -> Result<ExecutionOutcome, String> {
    if !plan.blockers.is_empty() {
        return Err("the virtual-machine plan has blockers".to_string());
    }
    if plan.deletions.is_empty() {
        return Ok(empty_outcome());
    }
    if !plan
        .ack_reasons
        .iter()
        .any(|reason| reason == "shutdown_not_verified")
    {
        return Err("the virtual-machine plan has no shutdown acknowledgement".to_string());
    }
    let options = VirtualMachineScanOptions {
        per_dir_timeout: opts.per_dir_timeout,
    };
    let current = scan_virtual_machines(Path::new(&snapshot.root), &options)?;
    let whitelist: Vec<PathBuf> = opts
        .whitelist
        .iter()
        .map(|rule| expand_tilde(rule))
        .collect();
    let context = DeletionContext::new(PathBuf::from(&snapshot.root)).with_whitelist(whitelist);
    let mut audit = VirtualMachineAudit::default();
    for item in &plan.deletions {
        let Some(record) = current
            .records
            .iter()
            .find(|record| record.path == item.path)
        else {
            audit.push(
                item,
                ExecutionResult::Skipped,
                DetailCode::VirtualMachineNotInScan,
                &[],
            );
            continue;
        };
        if record.kind != item.kind
            || record.format != item.format
            || record.size_bytes != item.size_bytes
            || record.file_count != item.file_count
            || record.last_updated_at != item.last_updated_at
        {
            audit.push(
                item,
                ExecutionResult::Skipped,
                DetailCode::VirtualMachineChanged,
                &[],
            );
            continue;
        }
        if validate_path_for_deletion(Path::new(&record.path), &context).is_err() {
            audit.push(
                item,
                ExecutionResult::Skipped,
                DetailCode::PreconditionFailed,
                &[],
            );
            continue;
        }
        match trash.trash(&record.path) {
            Ok(()) => audit.push(
                item,
                ExecutionResult::Ok,
                DetailCode::VirtualMachineTrashed,
                &[],
            ),
            Err(error) => audit.push(
                item,
                ExecutionResult::Failed,
                DetailCode::VirtualMachineTrashFailed,
                &[("error", DetailArg::Text(error))],
            ),
        }
    }
    let log_error = opts
        .log_path
        .as_ref()
        .and_then(|path| log::append(path, &audit.history).err())
        .map(|error| {
            format!(
                "{} ({error})",
                opts.log_path
                    .as_ref()
                    .map_or_else(String::new, |path| path.display().to_string())
            )
        });
    Ok(ExecutionOutcome {
        entries: audit.entries,
        history: audit.history,
        log_error,
    })
}

const fn empty_outcome() -> ExecutionOutcome {
    ExecutionOutcome {
        entries: Vec::new(),
        history: Vec::new(),
        log_error: None,
    }
}

#[derive(Default)]
struct VirtualMachineAudit {
    entries: Vec<ResultEntry>,
    history: Vec<HistoryEntry>,
}

impl VirtualMachineAudit {
    fn push(
        &mut self,
        item: &VirtualMachineDeletion,
        result: ExecutionResult,
        code: DetailCode,
        args: &[(&str, DetailArg)],
    ) {
        let detail_args: std::collections::BTreeMap<String, DetailArg> = args
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect();
        self.entries.push(ResultEntry {
            action: HistoryAction::TrashMove,
            target: item.path.clone(),
            result,
            detail_code: Some(code),
            detail_args: detail_args.clone(),
            detail: None,
            size_bytes: item.size_bytes,
        });
        self.history.push(HistoryEntry {
            at: format_rfc3339(SystemTime::now()),
            action: HistoryAction::TrashMove,
            target: item.path.clone(),
            reason_code: None,
            reason: Some(
                "explicit selection; shutdown acknowledged; moved to the system Trash".to_string(),
            ),
            result,
            size_bytes: item.size_bytes,
            detail_code: Some(code),
            detail_args,
            detail: None,
        });
    }
}

/// Inventories immediate VM bundles and disk images under a user-selected root.
///
/// Only immediate children are considered. A VM bundle is measured as a tree; a
/// disk image is measured by its logical file length. Symlinks are skipped so a
/// link cannot point the inventory at a different volume.
pub fn scan_virtual_machines(
    root: &Path,
    options: &VirtualMachineScanOptions,
) -> Result<VirtualMachineSnapshot, String> {
    let metadata = std::fs::symlink_metadata(root)
        .map_err(|error| format!("{} could not be read: {error}", host_path(root)))?;
    if !metadata.is_dir() {
        return Err(format!("{} is not a directory", host_path(root)));
    }
    let entries = std::fs::read_dir(root)
        .map_err(|error| format!("{} could not be listed: {error}", host_path(root)))?;
    let mut records = Vec::new();
    let mut warnings = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some((kind, format)) = classify(&path) else {
            continue;
        };
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            warnings.push(format!("{} could not be inspected", host_path(&path)));
            continue;
        };
        if metadata.file_type().is_symlink() {
            continue;
        }
        let (size_bytes, file_count, newest) = match kind {
            VirtualMachineKind::Bundle if metadata.is_dir() => {
                let measurement = measure_dir(&path, options.per_dir_timeout);
                if measurement.vanished {
                    continue;
                }
                if measurement.bytes.is_none() {
                    warnings.push(format!(
                        "size measurement of {} did not complete; its size is unknown",
                        host_path(&path)
                    ));
                }
                (measurement.bytes, measurement.files, measurement.newest)
            }
            VirtualMachineKind::DiskImage if metadata.is_file() => {
                (Some(metadata.len()), 1, metadata.modified().ok())
            }
            _ => continue,
        };
        records.push(VirtualMachineRecord {
            path: host_path(&path),
            name: name.to_string(),
            kind,
            format,
            size_bytes,
            file_count,
            last_updated_at: newest.map(format_rfc3339),
        });
    }
    records.sort_by(|left, right| {
        right
            .size_bytes
            .unwrap_or(0)
            .cmp(&left.size_bytes.unwrap_or(0))
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(VirtualMachineSnapshot {
        schema_version: VM_SCHEMA_VERSION,
        surface: SurfaceId::VirtualMachines,
        root: host_path(root),
        scanned_at: format_rfc3339(SystemTime::now()),
        records,
        warnings,
    })
}

/// Returns the item's kind and lower-case extension when the extension is one of
/// the standard formats this inventory recognises.
fn classify(path: &Path) -> Option<(VirtualMachineKind, String)> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if matches!(extension.as_str(), "utm" | "vmwarevm" | "pvm" | "vmbundle") {
        return Some((VirtualMachineKind::Bundle, extension));
    }
    if matches!(
        extension.as_str(),
        "qcow2" | "vmdk" | "vdi" | "vhdx" | "vhd" | "hdd" | "img" | "raw" | "iso"
    ) {
        return Some((VirtualMachineKind::DiskImage, extension));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        execute_virtual_machine_plan_with, plan_virtual_machines, scan_virtual_machines,
        VirtualMachineKind, VirtualMachineScanOptions, VirtualMachineTrash, VM_SCHEMA_VERSION,
    };
    use crate::cleanup::ExecuteOptions;
    use crate::surface::{SurfaceId, SURFACES};
    use std::cell::RefCell;
    use std::time::Duration;
    use tempfile::TempDir;

    fn options() -> VirtualMachineScanOptions {
        VirtualMachineScanOptions {
            per_dir_timeout: Duration::from_secs(5),
        }
    }

    fn execute_options() -> ExecuteOptions {
        ExecuteOptions {
            log_path: None,
            ..ExecuteOptions::default()
        }
    }

    #[derive(Default)]
    struct FakeTrash {
        calls: RefCell<Vec<String>>,
    }

    impl VirtualMachineTrash for FakeTrash {
        fn trash(&self, path: &str) -> Result<(), String> {
            self.calls.borrow_mut().push(path.to_string());
            Ok(())
        }
    }

    #[test]
    fn finds_bundles_and_disk_images_at_the_first_level_only() {
        let root = TempDir::new().expect("temp");
        let bundle = root.path().join("Ubuntu.utm");
        std::fs::create_dir_all(&bundle).expect("bundle");
        std::fs::write(bundle.join("disk.qcow2"), b"nested image").expect("nested");
        std::fs::write(root.path().join("server.qcow2"), b"disk bytes").expect("disk");
        std::fs::write(root.path().join("notes.txt"), b"not a VM").expect("note");
        std::fs::create_dir_all(root.path().join("nested").join("Other.utm")).expect("nested vm");

        let snapshot = scan_virtual_machines(root.path(), &options()).expect("scan");
        assert_eq!(snapshot.schema_version, VM_SCHEMA_VERSION);
        assert_eq!(snapshot.surface, SurfaceId::VirtualMachines);
        assert_eq!(snapshot.records.len(), 2);
        let disk = snapshot
            .records
            .iter()
            .find(|record| record.name == "server.qcow2")
            .expect("disk image");
        assert_eq!(disk.kind, VirtualMachineKind::DiskImage);
        assert_eq!(disk.format, "qcow2");
        assert_eq!(disk.size_bytes, Some(10));
        let bundle = snapshot
            .records
            .iter()
            .find(|record| record.name == "Ubuntu.utm")
            .expect("bundle");
        assert_eq!(bundle.kind, VirtualMachineKind::Bundle);
        assert_eq!(bundle.size_bytes, Some(12));
    }

    #[test]
    fn a_symlink_is_not_followed_into_the_inventory() {
        let root = TempDir::new().expect("temp");
        let outside = TempDir::new().expect("outside");
        let disk = outside.path().join("outside.qcow2");
        std::fs::write(&disk, b"outside bytes").expect("disk");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&disk, root.path().join("linked.qcow2")).expect("symlink");
        #[cfg(not(unix))]
        std::fs::copy(&disk, root.path().join("linked.qcow2")).expect("copy fallback");

        let snapshot = scan_virtual_machines(root.path(), &options()).expect("scan");
        #[cfg(unix)]
        assert_eq!(snapshot.records, Vec::new());
        #[cfg(not(unix))]
        assert_eq!(snapshot.records.len(), 1);
    }

    #[test]
    fn the_vm_surface_requires_an_explicit_plan() {
        let info = SURFACES
            .iter()
            .find(|surface| surface.id == SurfaceId::VirtualMachines)
            .expect("VM surface");
        assert!(info.implemented);
        assert!(!info.read_only);
    }

    #[test]
    fn a_plan_contains_only_explicit_paths() {
        let root = TempDir::new().expect("temp");
        let disk = root.path().join("server.qcow2");
        std::fs::write(&disk, b"disk bytes").expect("disk");
        let snapshot = scan_virtual_machines(root.path(), &options()).expect("scan");
        let plan = plan_virtual_machines(&snapshot, &[disk.display().to_string()]);
        assert_eq!(plan.deletions.len(), 1);
        assert_eq!(plan.ack_reasons, vec!["shutdown_not_verified".to_string()]);
    }

    #[test]
    fn a_vanished_vm_is_not_trashed() {
        let root = TempDir::new().expect("temp");
        let disk = root.path().join("server.qcow2");
        std::fs::write(&disk, b"disk bytes").expect("disk");
        let snapshot = scan_virtual_machines(root.path(), &options()).expect("scan");
        let plan = plan_virtual_machines(&snapshot, &[disk.display().to_string()]);
        std::fs::remove_file(&disk).expect("remove");
        let trash = FakeTrash::default();
        let outcome =
            execute_virtual_machine_plan_with(&plan, &snapshot, &execute_options(), &trash)
                .expect("execute");
        assert!(trash.calls.borrow().is_empty());
        assert_eq!(outcome.entries[0].result, crate::ExecutionResult::Skipped);
        assert_eq!(
            outcome.entries[0].detail_code,
            Some(crate::DetailCode::VirtualMachineNotInScan)
        );
    }

    #[test]
    fn a_selected_vm_is_trashed_after_the_recheck() {
        let root = TempDir::new().expect("temp");
        let disk = root.path().join("server.qcow2");
        std::fs::write(&disk, b"disk bytes").expect("disk");
        let snapshot = scan_virtual_machines(root.path(), &options()).expect("scan");
        let plan = plan_virtual_machines(&snapshot, &[disk.display().to_string()]);
        let trash = FakeTrash::default();
        let outcome =
            execute_virtual_machine_plan_with(&plan, &snapshot, &execute_options(), &trash)
                .expect("execute");
        assert_eq!(trash.calls.borrow().len(), 1);
        assert_eq!(outcome.entries[0].result, crate::ExecutionResult::Ok);
        assert_eq!(
            outcome.entries[0].detail_code,
            Some(crate::DetailCode::VirtualMachineTrashed)
        );
    }

    #[test]
    fn a_file_is_rejected_as_a_scan_root() {
        let root = TempDir::new().expect("temp");
        let file = root.path().join("Ubuntu.utm");
        std::fs::write(&file, b"not a directory").expect("file");
        assert!(scan_virtual_machines(&file, &options()).is_err());
    }
}
