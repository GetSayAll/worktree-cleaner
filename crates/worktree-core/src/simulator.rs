//! Simulator runtimes and devices, as a native cleanup surface.
//!
//! This is the first surface beyond the repository paths. It is deliberately
//! separate from `ProjectSnapshot`, the cache snapshots, and `CleanupPlan`:
//!
//! - the inventory comes from `xcrun simctl list --json`, not from a directory
//!   layout;
//! - a runtime is eligible only when Apple marks it available, no device is
//!   booted, and it has no associated devices; a device is always `Review`
//!   because its data can hold local state that no repository contains;
//! - deletion goes through `simctl`, not the Trash, so the plan and result say
//!   **permanent** before anything runs;
//! - every item is re-read after the plan and again after the command.
//!
//! The process boundary is the [`SimctlRunner`] trait, so tests exercise the
//! classification, planning, and execution without touching a real simulator.

use std::borrow::ToOwned;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::artifact::measure_dir;
use crate::cleanup::{ExecuteOptions, ExecutionOutcome};
use crate::log;
use crate::path::{host_path, whitelist_hit};
use crate::reason::{Reason, ReasonCode, SafetyAssessment, SafetyStatus};
use crate::surface::{CleanupSurface, SurfaceId, SurfaceInfo, SurfaceRecord};
use crate::timefmt::{elapsed_days, format_rfc3339, humanize_days, parse_rfc3339};
use crate::{DetailArg, DetailCode, ExecutionResult, HistoryAction, HistoryEntry, ResultEntry};

/// Contract version of the simulator inventory. Separate from every other
/// surface; adding a field here does not change `ProjectSnapshot`.
pub const SIMULATOR_SCHEMA_VERSION: u32 = 1;

/// C2: simulators unused for thirty days are cleanup candidates.
pub const SIMULATOR_IDLE_DAYS: u32 = 30;

/// Whether one record is a runtime image or a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimulatorKind {
    Runtime,
    Device,
}

/// One simulator inventory row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulatorRecord {
    pub kind: SimulatorKind,
    /// Runtime identifier or device UDID. This is what `simctl` accepts.
    pub identifier: String,
    pub name: String,
    /// Platform from the runtime name, e.g. `iOS`, `watchOS`.
    pub platform: String,
    pub version: String,
    /// `available`, `unavailable`, `booted`, or `shutdown`.
    pub state: String,
    /// Runtime bundle path or device data path. Used for display and whitelist
    /// checks; the deletion command is the identifier.
    pub path: String,
    /// Logical bytes from the runtime bundle or `simctl`'s `dataPathSize`.
    pub size_bytes: Option<u64>,
    /// Last use reported by the device list, when there is one. A runtime with no
    /// devices has no use time, so it stays `Review`.
    pub last_used_at: Option<String>,
    /// Number of devices that reference a runtime; zero for a device.
    pub associated_devices: u32,
    pub is_booted: bool,
    pub is_available: bool,
    pub safety: SafetyAssessment,
}

impl SurfaceRecord for SimulatorRecord {
    fn target(&self) -> &str {
        if self.path.is_empty() {
            &self.identifier
        } else {
            &self.path
        }
    }

    fn size_bytes(&self) -> Option<u64> {
        self.size_bytes
    }

    fn safety(&self) -> &SafetyAssessment {
        &self.safety
    }
}

/// Read-only simulator inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulatorSnapshot {
    pub schema_version: u32,
    /// The surface this payload belongs to. A consumer must not merge it with a
    /// project or cache snapshot.
    pub surface: SurfaceId,
    /// False on a platform where `simctl` does not exist. The records are empty
    /// and the page says why.
    pub supported: bool,
    pub scanned_at: String,
    pub records: Vec<SimulatorRecord>,
    pub warnings: Vec<String>,
}

/// One item selected for native simulator deletion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulatorDeletion {
    pub kind: SimulatorKind,
    pub identifier: String,
    pub name: String,
    pub platform: String,
    pub version: String,
    pub state: String,
    pub path: String,
    pub size_bytes: Option<u64>,
    pub last_used_at: Option<String>,
    /// Number of devices that referenced a runtime when the plan was made.
    pub associated_devices: u32,
    /// The safety level the plan was built from. A level change is a refusal;
    /// a `Safe` runtime that becomes `Review` because a device appeared must not
    /// ride the old plan into a permanent deletion.
    pub safety_status: SafetyStatus,
}

/// A simulator cleanup plan. It is not a `CleanupPlan`: the worktree and
/// artifact channels must never accept a simulator item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulatorPlan {
    pub deletions: Vec<SimulatorDeletion>,
    pub total_bytes: u64,
    /// Number of selected items with an unknown logical size.
    pub total_bytes_unknown: u32,
    pub blockers: Vec<String>,
    /// Always contains `permanent` when a deletion is present. The page also
    /// requires its own confirmation checkbox.
    pub ack_reasons: Vec<String>,
    /// Native simulator deletion is permanent; the page must say so.
    pub permanent: bool,
}

/// Injection points for a simulator scan.
#[derive(Debug, Clone)]
pub struct SimulatorScanOptions {
    pub idle_days: u32,
    pub per_dir_timeout: Duration,
    pub whitelist: Vec<PathBuf>,
    pub now: SystemTime,
}

impl Default for SimulatorScanOptions {
    fn default() -> Self {
        Self {
            idle_days: SIMULATOR_IDLE_DAYS,
            per_dir_timeout: Duration::from_mins(5),
            whitelist: Vec::new(),
            now: SystemTime::now(),
        }
    }
}

/// The process boundary. Tests provide a fake that returns recorded JSON.
pub trait SimctlRunner {
    fn run(&self, args: &[&str]) -> Result<String, String>;
}

/// Runs the system `xcrun simctl` command.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessSimctl;

impl SimctlRunner for ProcessSimctl {
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new("xcrun")
            .arg("simctl")
            .args(args)
            .output()
            .map_err(|error| format!("xcrun could not be started: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "xcrun simctl {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// A simulator surface bound to one runner and one set of options.
#[derive(Debug, Clone)]
pub struct SimulatorSurface<R> {
    runner: R,
    scan_options: SimulatorScanOptions,
    execute_options: ExecuteOptions,
}

impl<R: SimctlRunner> SimulatorSurface<R> {
    pub const fn new(
        runner: R,
        scan_options: SimulatorScanOptions,
        execute_options: ExecuteOptions,
    ) -> Self {
        Self {
            runner,
            scan_options,
            execute_options,
        }
    }

    /// The read-only inventory used by both the page and the executor's re-check.
    pub fn scan_with_runner(
        runner: &R,
        options: &SimulatorScanOptions,
    ) -> Result<SimulatorSnapshot, String> {
        if !cfg!(target_os = "macos") {
            return Ok(unsupported_snapshot());
        }
        let runtimes = runner.run(&["list", "--json", "runtimes"])?;
        let devices = runner.run(&["list", "--json", "devices"])?;
        parse_inventory(&runtimes, &devices, options)
    }

    /// Builds a plan from the current snapshot and selected identifiers.
    ///
    /// Duplicate identifiers are collapsed. An item that is no longer present,
    /// or is `Unsafe`, becomes a blocker rather than silently disappearing.
    pub fn plan_from_snapshot(snapshot: &SimulatorSnapshot, selected: &[String]) -> SimulatorPlan {
        let mut deletions = Vec::new();
        let mut blockers = Vec::new();
        let mut seen = HashSet::new();
        for identifier in selected {
            if !seen.insert(identifier.as_str()) {
                continue;
            }
            let Some(record) = snapshot
                .records
                .iter()
                .find(|record| record.identifier == *identifier)
            else {
                blockers.push(format!(
                    "{identifier} is no longer in the simulator inventory"
                ));
                continue;
            };
            if record.safety.status == SafetyStatus::Unsafe {
                blockers.push(format!(
                    "{} cannot be removed: {}",
                    record.name,
                    record
                        .safety
                        .reasons
                        .iter()
                        .max_by_key(|reason| reason.severity)
                        .map_or("a hard check failed", |reason| reason.text.as_str())
                ));
                continue;
            }
            deletions.push(SimulatorDeletion {
                kind: record.kind,
                identifier: record.identifier.clone(),
                name: record.name.clone(),
                platform: record.platform.clone(),
                version: record.version.clone(),
                state: record.state.clone(),
                path: record.path.clone(),
                size_bytes: record.size_bytes,
                last_used_at: record.last_used_at.clone(),
                associated_devices: record.associated_devices,
                safety_status: record.safety.status,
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
            vec!["permanent".to_string()]
        };
        SimulatorPlan {
            deletions,
            total_bytes,
            total_bytes_unknown,
            blockers,
            ack_reasons,
            permanent: true,
        }
    }

    fn recheck_plan(
        runner: &R,
        options: &SimulatorScanOptions,
        plan: &SimulatorPlan,
    ) -> Result<(), String> {
        let current = Self::scan_with_runner(runner, options)?;
        for item in &plan.deletions {
            let Some(record) = current
                .records
                .iter()
                .find(|record| record.kind == item.kind && record.identifier == item.identifier)
            else {
                return Err(format!(
                    "{} is no longer in the simulator inventory",
                    item.name
                ));
            };
            if item.safety_status == SafetyStatus::Unsafe
                || record.safety.status == SafetyStatus::Unsafe
                || record.safety.status != item.safety_status
            {
                return Err(format!(
                    "{} is not an allowed simulator deletion: {:?} -> {:?}",
                    item.name, item.safety_status, record.safety.status
                ));
            }
            if record.size_bytes != item.size_bytes {
                return Err(format!(
                    "{} changed size since the plan was made",
                    item.name
                ));
            }
            if let Some(rule) = whitelist_hit(Path::new(&record.path), &options.whitelist) {
                return Err(format!(
                    "{} is now protected by the whitelist rule {}",
                    item.name,
                    host_path(&rule)
                ));
            }
            if record.last_used_at != item.last_used_at {
                return Err(format!("{} was used after the plan was made", item.name));
            }
            if record.associated_devices != item.associated_devices {
                return Err(format!(
                    "{} gained or lost devices after the plan was made",
                    item.name
                ));
            }
        }
        Ok(())
    }

    fn execute_plan(
        runner: &R,
        options: &SimulatorScanOptions,
        execute_options: &ExecuteOptions,
        _snapshot: &SimulatorSnapshot,
        plan: &SimulatorPlan,
    ) -> Result<ExecutionOutcome, String> {
        if !plan.blockers.is_empty() {
            return Err("the simulator plan has blockers".to_string());
        }
        if plan.deletions.is_empty() {
            return Ok(empty_outcome());
        }
        if !plan.ack_reasons.iter().any(|reason| reason == "permanent") {
            return Err("the simulator plan has no permanent-deletion acknowledgement".to_string());
        }
        Self::recheck_plan(runner, options, plan)?;
        let mut audit = SimulatorAudit::default();
        for item in &plan.deletions {
            let args = match item.kind {
                SimulatorKind::Runtime => {
                    vec![
                        "runtime".to_string(),
                        "delete".to_string(),
                        item.identifier.clone(),
                    ]
                }
                SimulatorKind::Device => vec!["delete".to_string(), item.identifier.clone()],
            };
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            match runner.run(&refs) {
                Ok(_) => audit.push(item, ExecutionResult::Ok, DetailCode::SimulatorDeleted, &[]),
                Err(error) => audit.push(
                    item,
                    ExecutionResult::Failed,
                    DetailCode::SimulatorDeleteFailed,
                    &[("error", DetailArg::Text(error))],
                ),
            }
        }
        // A command can exit zero while the inventory still lists the item. A
        // second read is the only evidence that the item is gone; if the read
        // itself fails, keep the command's answer rather than inventing one.
        if let Ok(after) = Self::scan_with_runner(runner, options) {
            for (entry, history) in audit.entries.iter_mut().zip(audit.history.iter_mut()) {
                let Some(item) = plan
                    .deletions
                    .iter()
                    .find(|item| format!("{} ({})", item.name, item.identifier) == entry.target)
                else {
                    continue;
                };
                if after
                    .records
                    .iter()
                    .any(|record| record.kind == item.kind && record.identifier == item.identifier)
                    && entry.result == ExecutionResult::Ok
                {
                    entry.result = ExecutionResult::Failed;
                    entry.detail_code = Some(DetailCode::SimulatorStillPresent);
                    entry.detail_args.clear();
                    history.result = ExecutionResult::Failed;
                    history.detail_code = Some(DetailCode::SimulatorStillPresent);
                    history.detail_args.clear();
                }
            }
        }
        let log_error = execute_options
            .log_path
            .as_ref()
            .and_then(|path| log::append(path, &audit.history).err())
            .map(|error| {
                format!(
                    "{} ({error})",
                    execute_options
                        .log_path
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
}

fn unsupported_snapshot() -> SimulatorSnapshot {
    SimulatorSnapshot {
        schema_version: SIMULATOR_SCHEMA_VERSION,
        surface: SurfaceId::Simulators,
        supported: false,
        scanned_at: format_rfc3339(SystemTime::now()),
        records: Vec::new(),
        warnings: vec!["the simulator inventory is only available on macOS".to_string()],
    }
}

const fn empty_outcome() -> ExecutionOutcome {
    ExecutionOutcome {
        entries: Vec::new(),
        history: Vec::new(),
        log_error: None,
    }
}

#[derive(Default)]
struct SimulatorAudit {
    entries: Vec<ResultEntry>,
    history: Vec<HistoryEntry>,
}

impl SimulatorAudit {
    fn push(
        &mut self,
        item: &SimulatorDeletion,
        result: ExecutionResult,
        code: DetailCode,
        args: &[(&str, DetailArg)],
    ) {
        let target = format!("{} ({})", item.name, item.identifier);
        let detail_args: BTreeMap<String, DetailArg> = args
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect();
        let entry = ResultEntry {
            action: HistoryAction::SimulatorDelete,
            target: target.clone(),
            result,
            detail_code: Some(code),
            detail_args: detail_args.clone(),
            detail: None,
            size_bytes: item.size_bytes,
        };
        self.history.push(HistoryEntry {
            at: format_rfc3339(SystemTime::now()),
            action: HistoryAction::SimulatorDelete,
            target,
            reason_code: None,
            reason: Some("explicit selection; native simctl deletion is permanent".to_string()),
            result,
            size_bytes: item.size_bytes,
            detail_code: Some(code),
            detail_args,
            detail: None,
        });
        self.entries.push(entry);
    }
}

/// The JSON shapes emitted by `simctl list --json`.
#[derive(Debug, Deserialize)]
struct RuntimeList {
    runtimes: Vec<RuntimeJson>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeJson {
    identifier: String,
    name: String,
    version: String,
    #[serde(default)]
    is_available: bool,
    #[serde(default)]
    is_internal: bool,
    runtime_root: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeviceList {
    devices: BTreeMap<String, Vec<DeviceJson>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeviceJson {
    udid: String,
    name: String,
    state: String,
    #[serde(default)]
    is_available: bool,
    data_path: Option<String>,
    data_path_size: Option<u64>,
    last_used_at: Option<String>,
}

fn parse_inventory(
    runtimes_json: &str,
    devices_json: &str,
    options: &SimulatorScanOptions,
) -> Result<SimulatorSnapshot, String> {
    let runtimes: RuntimeList = serde_json::from_str(runtimes_json)
        .map_err(|error| format!("the simulator runtime list could not be parsed: {error}"))?;
    let devices: DeviceList = serde_json::from_str(devices_json)
        .map_err(|error| format!("the simulator device list could not be parsed: {error}"))?;
    let mut records = Vec::new();
    let mut warnings = Vec::new();

    for runtime in &runtimes.runtimes {
        let associated = devices
            .devices
            .get(&runtime.identifier)
            .map_or(&[][..], Vec::as_slice);
        let booted = associated.iter().filter(|device| is_booted(device)).count();
        let path = runtime
            .runtime_root
            .as_deref()
            .and_then(runtime_bundle)
            .map_or_else(String::new, |path| host_path(&path));
        let measurement = if path.is_empty() {
            None
        } else {
            Some(measure_dir(Path::new(&path), options.per_dir_timeout))
        };
        let size_bytes = measurement
            .as_ref()
            .and_then(|measurement| measurement.bytes);
        if measurement
            .as_ref()
            .is_some_and(|measurement| measurement.bytes.is_none())
        {
            warnings.push(format!(
                "size measurement of {path} did not complete; its size is unknown"
            ));
        }
        let last_used = latest_device_use(associated);
        let unknown_age = associated.iter().any(|device| {
            device
                .last_used_at
                .as_deref()
                .and_then(parse_rfc3339)
                .is_none()
        });
        let mut reasons = runtime_reasons(
            runtime,
            &path,
            booted,
            u32::try_from(associated.len()).unwrap_or(u32::MAX),
            last_used.as_deref(),
            unknown_age,
            options,
        );
        if booted == 0
            && !associated.is_empty()
            && associated.iter().all(|device| !is_available(device))
        {
            reasons.push(Reason::review(
                ReasonCode::SimUnavailable,
                "all devices for this runtime are unavailable",
                format!(
                    "{} devices are listed but none is available",
                    associated.len()
                ),
            ));
        }
        if reasons.is_empty() {
            reasons.push(Reason::review(
                ReasonCode::SimCannotVerify,
                "could not complete the check",
                "no simulator evidence produced a decision",
            ));
        }
        records.push(SimulatorRecord {
            kind: SimulatorKind::Runtime,
            identifier: runtime.identifier.clone(),
            name: runtime.name.clone(),
            platform: platform_of(&runtime.name),
            version: runtime.version.clone(),
            state: if runtime.is_internal {
                "internal".to_string()
            } else if runtime.is_available {
                "available".to_string()
            } else {
                "unavailable".to_string()
            },
            path,
            size_bytes,
            last_used_at: last_used,
            associated_devices: u32::try_from(associated.len()).unwrap_or(u32::MAX),
            is_booted: booted > 0,
            is_available: runtime.is_available,
            safety: SafetyAssessment::from_reasons(reasons),
        });
    }

    for (runtime_id, runtime_devices) in &devices.devices {
        let runtime_name = runtimes
            .runtimes
            .iter()
            .find(|runtime| runtime.identifier == *runtime_id)
            .map_or_else(
                || {
                    runtime_id
                        .rsplit('.')
                        .next()
                        .unwrap_or(runtime_id)
                        .to_owned()
                },
                |runtime| runtime.name.clone(),
            );
        for device in runtime_devices {
            let path = device.data_path.clone().unwrap_or_default();
            let mut reasons = device_reasons(device, &path, options);
            if reasons.is_empty() {
                reasons.push(Reason::review(
                    ReasonCode::SimCannotVerify,
                    "could not complete the check",
                    "no simulator device evidence produced a decision",
                ));
            }
            records.push(SimulatorRecord {
                kind: SimulatorKind::Device,
                identifier: device.udid.clone(),
                name: device.name.clone(),
                platform: platform_of(&runtime_name),
                version: runtime_name.clone(),
                state: device.state.to_lowercase(),
                path,
                size_bytes: device.data_path_size,
                last_used_at: device.last_used_at.clone(),
                associated_devices: 0,
                is_booted: is_booted(device),
                is_available: is_available(device),
                safety: SafetyAssessment::from_reasons(reasons),
            });
        }
    }

    records.sort_by(|left, right| {
        right
            .size_bytes
            .unwrap_or(0)
            .cmp(&left.size_bytes.unwrap_or(0))
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.identifier.cmp(&right.identifier))
    });
    Ok(SimulatorSnapshot {
        schema_version: SIMULATOR_SCHEMA_VERSION,
        surface: SurfaceId::Simulators,
        supported: true,
        scanned_at: format_rfc3339(SystemTime::now()),
        records,
        warnings,
    })
}

fn runtime_reasons(
    runtime: &RuntimeJson,
    path: &str,
    booted: usize,
    associated: u32,
    last_used_at: Option<&str>,
    has_unknown_device_age: bool,
    options: &SimulatorScanOptions,
) -> Vec<Reason> {
    let mut reasons = Vec::new();
    if runtime.is_internal {
        reasons.push(Reason::blocking(
            ReasonCode::SimInternal,
            "Apple-internal simulator runtime",
            "xcrun reports isInternal; it is not a normal cleanup candidate",
        ));
    }
    if !runtime.is_available {
        reasons.push(Reason::review(
            ReasonCode::SimUnavailable,
            "the simulator runtime is unavailable",
            "xcrun reports isAvailable=false",
        ));
    }
    if booted > 0 {
        reasons.push(Reason::blocking(
            ReasonCode::SimInUse,
            "a device using this runtime is booted",
            format!("{booted} booted device(s) reference this runtime"),
        ));
    }
    if associated > 0 {
        reasons.push(Reason::review(
            ReasonCode::SimDevicesPresent,
            "devices still use this runtime",
            format!("{associated} device(s) reference it; their data may become unusable"),
        ));
        if booted == 0 {
            match last_used_at.and_then(parse_rfc3339) {
                Some(last_used)
                    if !has_unknown_device_age
                        && elapsed_days(options.now, last_used) <= u64::from(options.idle_days) =>
                {
                    reasons.push(Reason::blocking(
                        ReasonCode::SimRecentActivity,
                        "used within the idle window",
                        format!(
                            "the newest device was last used {}",
                            humanize_days(elapsed_days(options.now, last_used))
                        ),
                    ));
                }
                Some(_) if !has_unknown_device_age => {}
                Some(_) | None => reasons.push(Reason::blocking(
                    ReasonCode::SimUnknownAge,
                    "last use is unknown",
                    "at least one device has no usable lastUsedAt; idleness cannot be established",
                )),
            }
        }
    }
    if let Some(rule) = whitelist_hit(Path::new(path), &options.whitelist) {
        reasons.push(Reason::blocking(
            ReasonCode::SimWhitelisted,
            "protected by a whitelist rule",
            format!("matches the whitelist rule {}", host_path(&rule)),
        ));
    }
    if associated == 0 && runtime.is_available && !runtime.is_internal {
        reasons.push(Reason::safe(
            ReasonCode::SimRebuildable,
            "regenerable simulator runtime",
            "no device references it; Apple can download the runtime again",
        ));
    }
    reasons
}

fn device_reasons(device: &DeviceJson, path: &str, options: &SimulatorScanOptions) -> Vec<Reason> {
    let mut reasons = Vec::new();
    if is_booted(device) {
        reasons.push(Reason::blocking(
            ReasonCode::SimInUse,
            "the simulator device is booted",
            "xcrun reports state=Booted",
        ));
    }
    if !is_available(device) {
        reasons.push(Reason::review(
            ReasonCode::SimUnavailable,
            "the simulator device is unavailable",
            "xcrun reports isAvailable=false",
        ));
    }
    if let Some(rule) = whitelist_hit(Path::new(path), &options.whitelist) {
        reasons.push(Reason::blocking(
            ReasonCode::SimWhitelisted,
            "protected by a whitelist rule",
            format!("matches the whitelist rule {}", host_path(&rule)),
        ));
    }
    reasons.push(Reason::review(
        ReasonCode::SimDeviceData,
        "the device may hold local app state",
        "simctl data can contain app data that is not in a repository",
    ));
    match device.last_used_at.as_deref().and_then(parse_rfc3339) {
        Some(last_used) => {
            let age = elapsed_days(options.now, last_used);
            if age <= u64::from(options.idle_days) {
                reasons.push(Reason::blocking(
                    ReasonCode::SimRecentActivity,
                    "used within the idle window",
                    format!("last used {}", humanize_days(age)),
                ));
            }
        }
        None => reasons.push(Reason::blocking(
            ReasonCode::SimUnknownAge,
            "last use is unknown",
            "simctl did not report lastUsedAt; idleness cannot be established",
        )),
    }
    reasons
}

fn latest_device_use(devices: &[DeviceJson]) -> Option<String> {
    devices
        .iter()
        .filter_map(|device| device.last_used_at.as_deref())
        .filter_map(|text| parse_rfc3339(text).map(|time| (time, text)))
        .max_by_key(|(time, _)| *time)
        .map(|(_, text)| text.to_string())
}

fn runtime_bundle(root: &str) -> Option<PathBuf> {
    Path::new(root)
        .ancestors()
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("simruntime"))
        })
        .map(Path::to_path_buf)
}

fn platform_of(name: &str) -> String {
    name.split_whitespace().next().unwrap_or(name).to_string()
}

fn is_booted(device: &DeviceJson) -> bool {
    device.state.eq_ignore_ascii_case("Booted")
}

const fn is_available(device: &DeviceJson) -> bool {
    device.is_available
}

/// The page's scan. On a platform without `simctl` it returns an explicit
/// unsupported snapshot rather than an empty success.
pub fn scan_simulators() -> Result<SimulatorSnapshot, String> {
    scan_simulators_with_options(&SimulatorScanOptions::default())
}

/// The page's scan with the user's activity window, whitelist, and size budget.
pub fn scan_simulators_with_options(
    options: &SimulatorScanOptions,
) -> Result<SimulatorSnapshot, String> {
    SimulatorSurface::scan_with_runner(&ProcessSimctl, options)
}

/// The page's executor. The caller supplies the snapshot the plan was built from.
pub fn execute_simulator_plan(
    plan: &SimulatorPlan,
    snapshot: &SimulatorSnapshot,
    execute_options: &ExecuteOptions,
) -> Result<ExecutionOutcome, String> {
    if !cfg!(target_os = "macos") {
        return Err("the simulator executor is only available on macOS".to_string());
    }
    let scan_options = SimulatorScanOptions {
        idle_days: SIMULATOR_IDLE_DAYS,
        per_dir_timeout: execute_options.per_dir_timeout,
        whitelist: execute_options
            .whitelist
            .iter()
            .map(|rule| crate::path::expand_tilde(rule))
            .collect(),
        now: execute_options.now,
    };
    SimulatorSurface::execute_plan(
        &ProcessSimctl,
        &scan_options,
        execute_options,
        snapshot,
        plan,
    )
}

impl<R: SimctlRunner> CleanupSurface for SimulatorSurface<R> {
    type Snapshot = SimulatorSnapshot;
    type Plan = SimulatorPlan;
    type Error = String;

    const INFO: SurfaceInfo = crate::surface::SURFACES[4];

    fn scan(&self) -> Result<Self::Snapshot, Self::Error> {
        Self::scan_with_runner(&self.runner, &self.scan_options)
    }

    fn plan(&self, snapshot: &Self::Snapshot, selected: &[String]) -> Self::Plan {
        Self::plan_from_snapshot(snapshot, selected)
    }

    fn recheck(&self, snapshot: &Self::Snapshot, plan: &Self::Plan) -> Result<(), Self::Error> {
        let _ = snapshot;
        Self::recheck_plan(&self.runner, &self.scan_options, plan)
    }

    fn execute(
        &self,
        snapshot: &Self::Snapshot,
        plan: &Self::Plan,
    ) -> Result<ExecutionOutcome, Self::Error> {
        Self::execute_plan(
            &self.runner,
            &self.scan_options,
            &self.execute_options,
            snapshot,
            plan,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_inventory, SimulatorKind, SimulatorScanOptions, SimulatorSurface};
    use crate::surface::SurfaceId;
    use std::cell::RefCell;
    use std::time::{Duration, UNIX_EPOCH};

    const RUNTIMES: &str = r#"{
      "runtimes": [
        {"identifier":"com.apple.CoreSimulator.SimRuntime.iOS-18-4","name":"iOS 18.4","version":"18.4","isAvailable":true,"isInternal":false,"runtimeRoot":"/nonexistent/iOS 18.4.simruntime/Contents/Resources/RuntimeRoot"},
        {"identifier":"com.apple.CoreSimulator.SimRuntime.iOS-27-0","name":"iOS 27.0","version":"27.0","isAvailable":true,"isInternal":false,"runtimeRoot":"/nonexistent/iOS 27.0.simruntime/Contents/Resources/RuntimeRoot"}
      ]
    }"#;

    const DEVICES: &str = r#"{
      "devices": {
        "com.apple.CoreSimulator.SimRuntime.iOS-18-4": [
          {"udid":"OLD","name":"Old iPhone","state":"Shutdown","isAvailable":true,"dataPath":"/tmp/OLD","dataPathSize":100,"lastUsedAt":"2020-01-01T00:00:00Z"},
          {"udid":"BOOTED","name":"Running iPhone","state":"Booted","isAvailable":true,"dataPath":"/tmp/BOOTED","dataPathSize":200,"lastUsedAt":"2026-11-28T00:00:00Z"}
        ],
        "com.apple.CoreSimulator.SimRuntime.iOS-27-0": [
          {"udid":"NEW","name":"New iPhone","state":"Shutdown","isAvailable":true,"dataPath":"/tmp/NEW","dataPathSize":300,"lastUsedAt":"2026-11-28T00:00:00Z"}
        ]
      }
    }"#;

    fn options() -> SimulatorScanOptions {
        SimulatorScanOptions {
            idle_days: 30,
            per_dir_timeout: Duration::from_millis(50),
            whitelist: Vec::new(),
            now: UNIX_EPOCH + Duration::from_hours(498_864), // 2026-11-29
        }
    }

    #[test]
    fn parses_runtimes_and_devices_into_separate_records() {
        let snapshot = parse_inventory(RUNTIMES, DEVICES, &options()).expect("parse");
        assert_eq!(snapshot.surface, SurfaceId::Simulators);
        assert_eq!(snapshot.records.len(), 5);
        assert!(snapshot
            .records
            .iter()
            .any(|record| record.identifier == "OLD" && record.kind == SimulatorKind::Device));
        assert!(snapshot
            .records
            .iter()
            .any(|record| record.identifier.contains("iOS-18-4")
                && record.kind == SimulatorKind::Runtime));
    }

    #[test]
    fn a_booted_device_and_its_runtime_are_unsafe() {
        let snapshot = parse_inventory(RUNTIMES, DEVICES, &options()).expect("parse");
        let booted = snapshot
            .records
            .iter()
            .find(|record| record.identifier == "BOOTED")
            .expect("booted device");
        assert_eq!(booted.safety.status, crate::reason::SafetyStatus::Unsafe);
        let runtime = snapshot
            .records
            .iter()
            .find(|record| {
                record.identifier.contains("iOS-18-4") && record.kind == SimulatorKind::Runtime
            })
            .expect("runtime");
        assert_eq!(runtime.safety.status, crate::reason::SafetyStatus::Unsafe);
    }

    #[test]
    fn a_runtime_with_no_devices_is_rebuildable() {
        let snapshot = parse_inventory(RUNTIMES, r#"{"devices":{}}"#, &options()).expect("parse");
        let runtime = snapshot
            .records
            .iter()
            .find(|record| record.kind == SimulatorKind::Runtime)
            .expect("runtime");
        assert_eq!(runtime.safety.status, crate::reason::SafetyStatus::Safe);
        assert!(runtime
            .safety
            .reasons
            .iter()
            .any(|reason| reason.code.as_str() == "sim.rebuildable"));
    }

    #[test]
    fn a_device_is_review_because_its_data_may_be_local() {
        let snapshot = parse_inventory(RUNTIMES, DEVICES, &options()).expect("parse");
        let device = snapshot
            .records
            .iter()
            .find(|record| record.identifier == "OLD")
            .expect("device");
        assert_eq!(device.safety.status, crate::reason::SafetyStatus::Review);
        assert!(device
            .safety
            .reasons
            .iter()
            .any(|reason| reason.code.as_str() == "sim.device_data"));
    }

    #[test]
    fn a_recently_used_device_is_not_selectable() {
        let snapshot = parse_inventory(RUNTIMES, DEVICES, &options()).expect("parse");
        let device = snapshot
            .records
            .iter()
            .find(|record| record.identifier == "NEW")
            .expect("recent device");
        assert_eq!(device.safety.status, crate::reason::SafetyStatus::Unsafe);
        let plan =
            SimulatorSurface::<NoRunner>::plan_from_snapshot(&snapshot, &["NEW".to_string()]);
        assert_eq!(plan.deletions, Vec::new());
        assert_eq!(plan.blockers.len(), 1);
    }

    #[test]
    fn a_runtime_with_only_recent_devices_is_not_selectable() {
        let snapshot = parse_inventory(RUNTIMES, DEVICES, &options()).expect("parse");
        let runtime = snapshot
            .records
            .iter()
            .find(|record| {
                record.identifier.contains("iOS-27-0") && record.kind == SimulatorKind::Runtime
            })
            .expect("runtime");
        assert_eq!(runtime.safety.status, crate::reason::SafetyStatus::Unsafe);
    }

    #[test]
    fn an_unknown_last_use_is_not_selectable() {
        let devices = r#"{"devices":{"com.apple.CoreSimulator.SimRuntime.iOS-18-4":[{"udid":"UNKNOWN","name":"Unknown","state":"Shutdown","isAvailable":true,"dataPath":"/tmp/UNKNOWN","dataPathSize":100}]}}"#;
        let snapshot = parse_inventory(RUNTIMES, devices, &options()).expect("parse");
        let device = snapshot
            .records
            .iter()
            .find(|record| record.identifier == "UNKNOWN")
            .expect("device");
        assert_eq!(device.safety.status, crate::reason::SafetyStatus::Unsafe);
    }

    #[test]
    fn a_runtime_with_one_unknown_device_age_is_unsafe() {
        let devices = r#"{"devices":{"com.apple.CoreSimulator.SimRuntime.iOS-18-4":[{"udid":"OLD","name":"Old","state":"Shutdown","isAvailable":true,"dataPath":"/tmp/OLD","dataPathSize":100,"lastUsedAt":"2020-01-01T00:00:00Z"},{"udid":"UNKNOWN","name":"Unknown","state":"Shutdown","isAvailable":true,"dataPath":"/tmp/UNKNOWN","dataPathSize":100}]}}"#;
        let snapshot = parse_inventory(RUNTIMES, devices, &options()).expect("parse");
        let runtime = snapshot
            .records
            .iter()
            .find(|record| {
                record.identifier.contains("iOS-18-4") && record.kind == SimulatorKind::Runtime
            })
            .expect("runtime");
        assert_eq!(runtime.safety.status, crate::reason::SafetyStatus::Unsafe);
        assert!(runtime
            .safety
            .reasons
            .iter()
            .any(|reason| reason.code.as_str() == "sim.unknown_age"));
    }

    #[test]
    fn a_plan_refuses_an_unsafe_item() {
        let snapshot = parse_inventory(RUNTIMES, DEVICES, &options()).expect("parse");
        let plan =
            SimulatorSurface::<NoRunner>::plan_from_snapshot(&snapshot, &["BOOTED".to_string()]);
        assert_eq!(plan.deletions, Vec::new());
        assert_eq!(plan.blockers.len(), 1);
        assert!(plan.permanent);
    }

    #[derive(Default)]
    struct FakeRunner {
        calls: RefCell<Vec<Vec<String>>>,
    }

    impl super::SimctlRunner for FakeRunner {
        fn run(&self, args: &[&str]) -> Result<String, String> {
            self.calls
                .borrow_mut()
                .push(args.iter().map(|arg| (*arg).to_string()).collect());
            match (args.first().copied(), args.get(1).copied()) {
                (Some("list"), Some("--json")) => Ok(RUNTIMES.to_string()),
                _ => Ok(String::new()),
            }
        }
    }

    #[derive(Default)]
    struct NoRunner;

    impl super::SimctlRunner for NoRunner {
        fn run(&self, _args: &[&str]) -> Result<String, String> {
            Err("no runner".to_string())
        }
    }

    #[cfg(target_os = "macos")]
    #[derive(Default)]
    struct DeletingRunner {
        deleted: RefCell<bool>,
        calls: RefCell<Vec<Vec<String>>>,
    }

    #[cfg(target_os = "macos")]
    impl super::SimctlRunner for DeletingRunner {
        fn run(&self, args: &[&str]) -> Result<String, String> {
            self.calls
                .borrow_mut()
                .push(args.iter().map(|arg| (*arg).to_string()).collect());
            match (args.first().copied(), args.get(1).copied()) {
                (Some("list"), Some("--json")) if args.get(2) == Some(&"runtimes") => {
                    if *self.deleted.borrow() {
                        Ok(r#"{"runtimes":[]}"#.to_string())
                    } else {
                        Ok(RUNTIMES.to_string())
                    }
                }
                (Some("list"), Some("--json")) => Ok(r#"{"devices":{}}"#.to_string()),
                (Some("runtime"), Some("delete")) => {
                    *self.deleted.borrow_mut() = true;
                    Ok(String::new())
                }
                _ => Ok(String::new()),
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_plan_that_claims_unsafe_is_refused_by_the_executor() {
        let snapshot = parse_inventory(RUNTIMES, r#"{"devices":{}}"#, &options()).expect("parse");
        let mut plan = SimulatorSurface::<DeletingRunner>::plan_from_snapshot(
            &snapshot,
            &["com.apple.CoreSimulator.SimRuntime.iOS-18-4".to_string()],
        );
        plan.deletions[0].safety_status = crate::reason::SafetyStatus::Unsafe;
        let runner = DeletingRunner::default();
        let error = SimulatorSurface::<DeletingRunner>::execute_plan(
            &runner,
            &options(),
            &crate::cleanup::ExecuteOptions::default(),
            &snapshot,
            &plan,
        )
        .expect_err("an unsafe claim must be refused");
        assert!(error.contains("not an allowed simulator deletion"));
        assert!(!runner
            .calls
            .borrow()
            .iter()
            .any(|args| args.get(1) == Some(&"delete".to_string())));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn deleting_a_runtime_uses_simctl_and_records_an_ok_result() {
        let snapshot = parse_inventory(RUNTIMES, r#"{"devices":{}}"#, &options()).expect("parse");
        let plan = SimulatorSurface::<DeletingRunner>::plan_from_snapshot(
            &snapshot,
            &["com.apple.CoreSimulator.SimRuntime.iOS-18-4".to_string()],
        );
        let runner = DeletingRunner::default();
        let outcome = SimulatorSurface::<DeletingRunner>::execute_plan(
            &runner,
            &options(),
            &crate::cleanup::ExecuteOptions::default(),
            &snapshot,
            &plan,
        )
        .expect("execute");
        assert_eq!(outcome.entries.len(), 1);
        assert_eq!(outcome.entries[0].result, crate::ExecutionResult::Ok);
        assert_eq!(
            outcome.entries[0].detail_code,
            Some(crate::DetailCode::SimulatorDeleted)
        );
        assert_eq!(outcome.history[0].result, crate::ExecutionResult::Ok);
        assert!(runner.calls.borrow().iter().any(|args| {
            args == &vec![
                "runtime".to_string(),
                "delete".to_string(),
                "com.apple.CoreSimulator.SimRuntime.iOS-18-4".to_string(),
            ]
        }));
    }

    #[cfg(target_os = "macos")]
    #[derive(Default)]
    struct LyingRunner {
        calls: RefCell<Vec<Vec<String>>>,
    }

    #[cfg(target_os = "macos")]
    impl super::SimctlRunner for LyingRunner {
        fn run(&self, args: &[&str]) -> Result<String, String> {
            self.calls
                .borrow_mut()
                .push(args.iter().map(|arg| (*arg).to_string()).collect());
            match (args.first().copied(), args.get(1).copied()) {
                (Some("list"), Some("--json")) if args.get(2) == Some(&"runtimes") => {
                    Ok(RUNTIMES.to_string())
                }
                (Some("list"), Some("--json")) => Ok(r#"{"devices":{}}"#.to_string()),
                _ => Ok(String::new()),
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_zero_exit_that_leaves_the_item_present_is_not_reported_as_deleted() {
        let snapshot = parse_inventory(RUNTIMES, r#"{"devices":{}}"#, &options()).expect("parse");
        let plan = SimulatorSurface::<LyingRunner>::plan_from_snapshot(
            &snapshot,
            &["com.apple.CoreSimulator.SimRuntime.iOS-18-4".to_string()],
        );
        let runner = LyingRunner::default();
        let outcome = SimulatorSurface::<LyingRunner>::execute_plan(
            &runner,
            &options(),
            &crate::cleanup::ExecuteOptions::default(),
            &snapshot,
            &plan,
        )
        .expect("execute");
        assert_eq!(outcome.entries[0].result, crate::ExecutionResult::Failed);
        assert_eq!(
            outcome.entries[0].detail_code,
            Some(crate::DetailCode::SimulatorStillPresent)
        );
        assert_eq!(outcome.history[0].result, crate::ExecutionResult::Failed);
    }

    #[test]
    #[ignore = "reads the real macOS simulator service"]
    #[cfg(target_os = "macos")]
    fn real_simctl_inventory_parses() {
        let snapshot = super::scan_simulators().expect("real simctl inventory");
        assert!(snapshot.supported);
        assert!(snapshot
            .records
            .iter()
            .any(|record| record.kind == SimulatorKind::Runtime));
    }

    #[test]
    fn the_plan_carries_the_native_permanent_notice() {
        let snapshot = parse_inventory(RUNTIMES, r#"{"devices":{}}"#, &options()).expect("parse");
        let plan = SimulatorSurface::<FakeRunner>::plan_from_snapshot(
            &snapshot,
            &["com.apple.CoreSimulator.SimRuntime.iOS-18-4".to_string()],
        );
        assert_eq!(plan.deletions.len(), 1);
        assert!(plan.permanent);
        assert_eq!(plan.ack_reasons, vec!["permanent".to_string()]);
    }

    #[test]
    fn a_plan_does_not_accept_an_item_from_another_surface() {
        let snapshot = parse_inventory(RUNTIMES, r#"{"devices":{}}"#, &options()).expect("parse");
        let plan =
            SimulatorSurface::<NoRunner>::plan_from_snapshot(&snapshot, &["missing".to_string()]);
        assert_eq!(plan.deletions, Vec::new());
        assert_eq!(plan.deletions.len(), 0);
    }
}
