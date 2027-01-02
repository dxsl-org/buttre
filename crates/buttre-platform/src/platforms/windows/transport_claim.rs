//! The TSF transport claim — how the hook learns that the text service owns
//! the foreground window, and when TSF becomes active again (`ADR-0006`).
//!
//! Windows runs two delivery paths with different coverage: TSF reaches
//! cooperating apps (including elevated windows, where UIPI blocks the hook's
//! `SendInput`), the hook reaches nearly everything else. Both acting on the
//! SAME keystroke writes it twice and corrupts the user's text. This module is
//! the arbitration: the DLL PUBLISHES "process N hosts my text service" when
//! Windows activates or focuses it, and the hook STANDS DOWN whenever the
//! foreground window (or its focused child, e.g. UWP under
//! `ApplicationFrameHost.exe`) belongs to that process.
//!
//! Failure asymmetry drives every default here (ADR-0003 invariant 4): "no
//! layer runs" is a visible nuisance the user retypes; "both run" is garbled
//! text they cannot explain. So the claim means STAND DOWN, never "go" — a
//! corrupt or hostile value can silence the hook (annoying, diagnosable), but
//! nothing written into this region can make two layers type at once.
//!
//! ## Shape
//!
//! One named file mapping (`Local\buttre_tsf_claim_v2`) holding two `AtomicU32`
//! words (8 bytes):
//! - `claimed_pid`: the PROCESS id currently hosting an ACTIVE buttre text
//!   service, or `0` for none.
//! - `activation_epoch`: monotonic counter incremented every time ANY process
//!   runs `TextService::Activate` or `OnActivated(ours, true)` — lets a running
//!   Hook tray detect immediately when the user switches `Win+Space` back to
//!   `buttre Vietnamese` and exit cleanly (`TakeoverTracker`).
//!
//! Versioned (`_v2`) on purpose: an already-running process from an older
//! install may still hold the legacy 4-byte `Local\buttre_tsf_claim` section
//! open until Explorer restarts, and requesting an 8-byte view on a 4-byte
//! section fails `MapViewOfFile`.
//!
//! ## Self-healing
//!
//! A host app that crashes never clears its claim. The reader therefore
//! verifies the claimed process still exists before honouring it —
//! `OpenProcess` + `GetExitCodeProcess`, on the READER side, because a dead
//! writer by definition cannot clean up after itself.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE};
use windows::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Shared cross-process cell backed by `Local\buttre_tsf_claim_v2`.
#[repr(C)]
struct ClaimCell {
    claimed_pid: AtomicU32,
    activation_epoch: AtomicU32,
}

/// The shared cell — see module docs. `None` when the mapping could not be
/// created/mapped: publishing degrades to a no-op and reading to "no claim".
fn claim_cell() -> Option<&'static ClaimCell> {
    static CELL: OnceLock<Option<&'static ClaimCell>> = OnceLock::new();
    *CELL.get_or_init(|| {
        const SIZE: usize = std::mem::size_of::<ClaimCell>();
        // SAFETY: CreateFileMappingW with INVALID_HANDLE_VALUE creates (or
        // opens, if another process got there first — ERROR_ALREADY_EXISTS is
        // success with the existing object) a pagefile-backed mapping of 8
        // bytes, zero-initialised by the kernel on first creation. The view is
        // never unmapped: it lives for the process lifetime and OS teardown
        // reclaims it. Page-aligned read-write memory satisfies ClaimCell's
        // 4-byte alignment and size; cross-process aligned u32 atomics are
        // architectural on x86/x86_64/aarch64.
        unsafe {
            let mapping = CreateFileMappingW(
                HANDLE(usize::MAX as *mut _), // INVALID_HANDLE_VALUE: pagefile-backed
                None,
                PAGE_READWRITE,
                0,
                SIZE as u32,
                w!("Local\\buttre_tsf_claim_v2"),
            )
            .ok()?;
            let view = MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, SIZE);
            if view.Value.is_null() {
                let _ = CloseHandle(mapping);
                return None;
            }
            Some(&*(view.Value as *const ClaimCell))
        }
    })
}

/// DLL side: claim the foreground for this host process's text service.
///
/// Called on focus gain (`OnSetFocus`, `OnSetThreadFocus`). Does not bump
/// `activation_epoch` because focus changes within already-active TSF sessions
/// are distinct from newly activating `buttre Vietnamese`.
pub fn publish(process_id: u32) {
    if let Some(cell) = claim_cell() {
        cell.claimed_pid.store(process_id, Ordering::Release);
    }
}

/// DLL side: announce that `buttre Vietnamese` was activated in `process_id`.
///
/// Publishes `process_id` AND bumps `activation_epoch` so a running Hook tray
/// sees the switch back to TSF and exits cleanly.
pub fn notify_activated(process_id: u32) {
    if let Some(cell) = claim_cell() {
        cell.claimed_pid.store(process_id, Ordering::Release);
        cell.activation_epoch.fetch_add(1, Ordering::AcqRel);
    }
}

/// DLL side: release the claim, but only if this process still owns it.
///
/// Compare-exchange prevents app A tearing down from wiping app B's live claim.
pub fn release(process_id: u32) {
    if let Some(cell) = claim_cell() {
        let _ =
            cell.claimed_pid
                .compare_exchange(process_id, 0, Ordering::AcqRel, Ordering::Relaxed);
    }
}

/// Clear any active claim unconditionally (used when explicitly switching
/// Windows away from `buttre Vietnamese` to start Hook mode).
pub fn clear_claim() {
    if let Some(cell) = claim_cell() {
        cell.claimed_pid.store(0, Ordering::Release);
    }
}

/// Hook side: must the hook stand down for `foreground_process`?
///
/// True iff a live text service has claimed `foreground_process`.
pub fn is_claimed_by(foreground_process: u32) -> bool {
    if foreground_process == 0 {
        return false;
    }
    let Some(cell) = claim_cell() else {
        return false;
    };
    if cell.claimed_pid.load(Ordering::Acquire) != foreground_process {
        return false;
    }
    process_is_alive(foreground_process)
}

/// True when any live process currently holds a TSF claim.
pub fn has_live_claim() -> bool {
    let Some(cell) = claim_cell() else {
        return false;
    };
    let pid = cell.claimed_pid.load(Ordering::Acquire);
    pid != 0 && process_is_alive(pid)
}

/// Current TSF activation epoch (0 when the shared cell is unavailable or
/// before any activation in this session).
pub fn activation_epoch() -> u32 {
    claim_cell().map_or(0, |cell| cell.activation_epoch.load(Ordering::Acquire))
}

/// State machine used by the Windows Hook tray (`tray_app.rs`) to exit
/// completely when the user switches `Win+Space` back to `buttre Vietnamese`.
///
/// Arms only AFTER observing TSF inactive (`!profile_active && !live_claim`)
/// at least once:
/// - tolerates a brief settling window right after `"Chuyển sang chế độ Hook"`
///   switches the Windows layout to US;
/// - never suicide-exits on an exotic single-keyboard machine where switching
///   away from `buttre Vietnamese` was impossible (in that case `transport_claim`
///   still prevents double-typing in TSF windows).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TakeoverTracker {
    armed_epoch: Option<u32>,
}

impl TakeoverTracker {
    pub fn new() -> Self {
        Self { armed_epoch: None }
    }

    /// Feed a fresh observation. Returns `true` once TSF has taken over and
    /// the Hook tray should unhook and exit.
    pub fn observe(&mut self, profile_active: bool, live_claim: bool, epoch: u32) -> bool {
        match self.armed_epoch {
            None => {
                if !profile_active && !live_claim {
                    self.armed_epoch = Some(epoch);
                }
                false
            }
            Some(baseline) => epoch != baseline || profile_active || live_claim,
        }
    }
}

/// Is `process_id` still running? `false` on any failure so a crashed host app
/// cannot silence the hook forever.
fn process_is_alive(process_id: u32) -> bool {
    // SAFETY: OpenProcess with limited-information access returns a handle we
    // own and close; GetExitCodeProcess writes to a valid local.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) else {
            return false;
        };
        let mut code = 0u32;
        let alive = GetExitCodeProcess(handle, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(handle);
        alive
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::GetCurrentProcessId;

    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn no_claim_means_the_hook_runs() {
        let _guard = SERIAL.lock().unwrap();
        clear_claim();
        // SAFETY: GetCurrentProcessId has no preconditions.
        let me = unsafe { GetCurrentProcessId() };
        assert!(!is_claimed_by(me));
        assert!(!has_live_claim());
        assert!(!is_claimed_by(0), "pid 0 is never a valid claim");
    }

    #[test]
    fn a_live_claim_stands_the_hook_down_and_release_lifts_it() {
        let _guard = SERIAL.lock().unwrap();
        // SAFETY: GetCurrentProcessId has no preconditions.
        let me = unsafe { GetCurrentProcessId() };
        publish(me);
        assert!(is_claimed_by(me));
        assert!(has_live_claim());
        assert!(!is_claimed_by(me.wrapping_add(1)));
        release(me);
        assert!(!is_claimed_by(me));
        assert!(!has_live_claim());
    }

    #[test]
    fn notify_activated_publishes_pid_and_bumps_epoch() {
        let _guard = SERIAL.lock().unwrap();
        // SAFETY: GetCurrentProcessId has no preconditions.
        let me = unsafe { GetCurrentProcessId() };
        let before = activation_epoch();
        notify_activated(me);
        assert!(is_claimed_by(me));
        assert_eq!(activation_epoch(), before.wrapping_add(1));
        clear_claim();
        assert!(!has_live_claim());
    }

    #[test]
    fn release_only_clears_our_own_claim() {
        let _guard = SERIAL.lock().unwrap();
        // SAFETY: GetCurrentProcessId has no preconditions.
        let me = unsafe { GetCurrentProcessId() };
        publish(me);
        release(me.wrapping_add(7));
        assert!(is_claimed_by(me));
        release(me);
        assert!(!is_claimed_by(me));
    }

    #[test]
    fn a_dead_processes_claim_is_ignored() {
        let _guard = SERIAL.lock().unwrap();
        let child = std::process::Command::new("cmd")
            .args(["/C", "exit 0"])
            .spawn()
            .expect("spawn cmd");
        let dead_pid = child.id();
        child.wait_with_output().expect("child exits");

        publish(dead_pid);
        assert!(!is_claimed_by(dead_pid));
        assert!(!has_live_claim());
        release(dead_pid);
    }

    #[test]
    fn takeover_tracker_arms_only_after_tsf_inactive_then_triggers_on_any_signal() {
        let mut tracker = TakeoverTracker::new();
        // Still settling right after `--hook` launch: never triggers before arming.
        assert!(!tracker.observe(true, true, 5));
        assert!(!tracker.observe(false, true, 5));
        assert!(!tracker.observe(true, false, 5));
        // Settled on US keyboard: arms with baseline epoch 5.
        assert!(!tracker.observe(false, false, 5));
        // Stays quiet while US remains active.
        assert!(!tracker.observe(false, false, 5));
        // Triggers on epoch bump.
        assert!(tracker.observe(false, false, 6));

        // Triggers on profile_active becoming true.
        let mut t2 = TakeoverTracker::new();
        assert!(!t2.observe(false, false, 10));
        assert!(t2.observe(true, false, 10));

        // Triggers on live_claim becoming true.
        let mut t3 = TakeoverTracker::new();
        assert!(!t3.observe(false, false, 10));
        assert!(t3.observe(false, true, 10));
    }
}
