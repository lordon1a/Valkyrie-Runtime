//! A smaller streaming pool on a PC with little memory (`VICTORY_LOW_RAM`).
//!
//! The loader's budget word is the streaming pool's size and the loader's limit (exe: X-108,
//! X-245). The game writes it once, in its profile function (exe: X-30), called from the boot
//! function, which reads it on the very next instruction and makes the pool at exactly that
//! size (exe: X-108, X-289; X-323: a value written before that read resizes the pool). The pool's
//! pages are pagefile-backed sections committed whole (`pages`), so on a 16 GB PC its 6,236 MiB
//! are system memory the card's own heaps then lack (the D3D12 kernel memory failure of run
//! yigit9). A call-hook on that call (`sites\mem.patches.txt`) runs [`profile_written`] between
//! the write and the read: with low-RAM on, it lowers the word, so the pool is made smaller and
//! the loader keeps fewer bytes, exactly as if the game had chosen a smaller profile value (it
//! has one of its own, 3,977 MiB: X-30). Off (the default), the word is left as the game wrote it.
//!
//! `VICTORY_LOW_RAM=1` on; `auto` on when the PC has less than 24 GiB of memory; anything else
//! off. The size is 3/16 of the PC's memory (16 GiB: 3 GiB), at least 2 GiB, never above the
//! game's value; `VICTORY_LOW_RAM_POOL_MB=<n>` names it instead (same bounds).

use std::sync::atomic::{AtomicU64, Ordering};

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;
/// `auto` turns low-RAM on below this much PC memory.
const AUTO_BELOW: u64 = 24 * GIB;
/// The smallest pool low-RAM makes.
const FLOOR: u64 = 2 * GIB;

/// The word low-RAM wrote at boot (0: not written). The budget thread's ceiling (`budget`).
static WORD: AtomicU64 = AtomicU64::new(0);
static LOWERED: host::Counter = host::Counter::new("mem: low ram: streaming pool word lowered at boot (VICTORY_LOW_RAM)");

/// Whether low-RAM is on, from the switch's text and the PC's memory.
pub(crate) fn on_for(switch: Option<&str>, total_phys: u64) -> bool {
    match switch {
        Some("1") => true,
        Some("auto") => total_phys < AUTO_BELOW,
        _ => false,
    }
}

/// The pool word low-RAM writes: 3/16 of the PC's memory, or `asked_mb`, in whole MiB (the game's
/// own values are), at least [`FLOOR`] and the loader's running total `held` (exe: X-246), never
/// above the game's value.
pub(crate) fn pool_word(game: u64, total_phys: u64, asked_mb: Option<u64>, held: u64) -> u64 {
    let want = asked_mb.map_or(total_phys / 16 * 3, |m| m.saturating_mul(MIB));
    (want & !(MIB - 1)).max(FLOOR).max(held).min(game)
}

/// The low-RAM word written at boot, if any.
pub(crate) fn word() -> Option<u64> {
    Some(WORD.load(Ordering::Acquire)).filter(|&w| w != 0)
}

fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| on_for(std::env::var("VICTORY_LOW_RAM").ok().as_deref(), crate::status().ullTotalPhys))
}

/// After the game's profile function returns (call-hook site `mem_profile_budgets`, exe: X-30),
/// before the boot function reads the word for the pool (exe: X-108).
pub(crate) unsafe extern "system" fn profile_written(_ret: usize, _rcx: usize, _rdx: usize, _r8: usize, _r9: usize) {
    if !on() {
        return;
    }
    let (Some(at), Some(total)) = (crate::budget::site("loader_budget_word"), crate::budget::site("loader_total_word")) else {
        host::stub!("mem: low ram: no loader budget word or total in sites\\mem.sites.txt (the pool keeps the game's size)");
        return;
    };
    let word = unsafe { &*(at as *const AtomicU64) };
    let game = word.load(Ordering::Relaxed);
    let held = unsafe { &*(total as *const AtomicU64) }.load(Ordering::Relaxed);
    let phys = crate::status().ullTotalPhys;
    let asked = std::env::var("VICTORY_LOW_RAM_POOL_MB").ok().and_then(|s| s.trim().parse().ok());
    let new = pool_word(game, phys, asked, held);
    if new < game {
        word.store(new, Ordering::Relaxed);
        WORD.store(new, Ordering::Release);
        LOWERED.hit();
    }
    host::log!(
        "mem: low ram: loader budget word {} -> {} MiB before the streaming pool is made (PC memory {} MiB; exe: X-30, X-108); saved MB {}",
        game >> 20, new >> 20, phys >> 20, (game - new) >> 20
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: u64 = 0x1_85C0_0000; // 6,236 MiB (exe: X-30)

    #[test]
    fn off_unless_asked_and_auto_only_below_24_gib() {
        assert!(!on_for(None, 16 * GIB));
        assert!(!on_for(Some("0"), 16 * GIB));
        assert!(!on_for(Some("yes"), 16 * GIB));
        assert!(on_for(Some("1"), 64 * GIB));
        assert!(on_for(Some("auto"), 16 * GIB));
        assert!(!on_for(Some("auto"), 24 * GIB));
        assert!(!on_for(Some("auto"), 32 * GIB));
    }

    #[test]
    fn the_pool_is_three_sixteenths_of_the_pc_in_whole_mib_within_its_bounds() {
        // 16,088 MB (run yigit9's PC): 3,016 MiB, 3,220 MiB below the game's.
        let phys = 16088 * MIB;
        let w = pool_word(GAME, phys, None, 0);
        assert_eq!(w, 3016 * MIB);
        assert_eq!((GAME - w) >> 20, 3220);
        // An odd memory size still gives whole MiB.
        assert_eq!(pool_word(GAME, 16 * GIB + 12345, None, 0) % MIB, 0);
        // Little memory: the floor.
        assert_eq!(pool_word(GAME, 8 * GIB, None, 0), FLOOR);
        // Much memory: never above the game's own value.
        assert_eq!(pool_word(GAME, 64 * GIB, None, 0), GAME);
        // Never below what the loader already holds (exe: X-246).
        assert_eq!(pool_word(GAME, 16 * GIB, None, 4000 * MIB), 4000 * MIB);
    }

    #[test]
    fn an_asked_size_keeps_the_same_bounds() {
        assert_eq!(pool_word(GAME, 16 * GIB, Some(3977), 0), 3977 * MIB);
        assert_eq!(pool_word(GAME, 16 * GIB, Some(100), 0), FLOOR);
        assert_eq!(pool_word(GAME, 16 * GIB, Some(99_999), 0), GAME);
        assert_eq!(pool_word(GAME, 16 * GIB, Some(u64::MAX), 0), GAME);
    }

    #[test]
    fn off_the_hook_leaves_the_word_alone() {
        // The hook reads the switch once; mem's tests never set it, so it is off here.
        unsafe { profile_written(0, 0, 0, 0, 0) };
        assert_eq!(word(), None);
    }
}
