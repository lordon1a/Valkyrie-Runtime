//! `VICTORY_OUTPUT=<satır>` (30.11, upstream 6a50999'un X-727 parçası): oyunun başlangıçta okuduğu
//! ekran seçeneği (seçenek bloğu +0x204/+0x208) en çok o kadar satıra indirilir; oyun çıkışı ve ona
//! bağlı hedefler (render = çıkış x 2/3) küçülür. Series S gerçekte en çok 1440p çıkış verir; bizde
//! oyun 3840x2160 seçiyordu (S arayüz düzlemi 4K). Site `gfx_output_option` (sites/gfx.patches.txt,
//! exe 0x1e0fb69: `mov al,[rdi+0x1e8]; mov [rsi+0x13c],al`; hemen sonra blok +0x1fc..0x20b okunur).
//! Ayar uygulandığında çıkışı yeniden yazan fonksiyon (X-727'nin ikinci sitesi) henüz yok.

static FITTED: host::Counter = host::Counter::new("gfx: display options fitted to VICTORY_OUTPUT's lines at start");

fn lines() -> u32 {
    static N: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("VICTORY_OUTPUT").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0))
}

/// (w, h) at most `n` lines, its shape kept; an unset option (h 0) is the 16:9 row of `n` lines.
fn fit(w: u32, h: u32, n: u32) -> (u32, u32) {
    match () {
        _ if n == 0 || (h != 0 && h <= n) => (w, h),
        _ if h == 0 => (n * 16 / 9, n),
        _ => ((w as u64 * n as u64 / h as u64) as u32, n),
    }
}

/// Site `gfx_output_option` (registers rdi = the option block, rsi = the settings).
///
/// # Safety
/// Called by the site only.
pub(crate) unsafe extern "system" fn option(block: usize, settings: usize, _: usize, _: usize) {
    unsafe {
        *((settings + 0x13c) as *mut u8) = *((block + 0x1e8) as *const u8);
        let (pw, ph) = ((block + 0x204) as *mut u32, (block + 0x208) as *mut u32);
        let (w, h) = (*pw, *ph);
        let f = fit(w, h, lines());
        host::log!("gfx: output: display option {w}x{h} at start{}", if f != (w, h) { format!(", fitted to {}x{} (VICTORY_OUTPUT)", f.0, f.1) } else { String::new() });
        if f != (w, h) {
            FITTED.hit();
            (*pw, *ph) = f;
        }
    }
}

#[test]
fn fit_keeps_shape() {
    assert_eq!(fit(3840, 2160, 1080), (1920, 1080));
    assert_eq!(fit(3840, 2160, 1440), (2560, 1440));
    assert_eq!(fit(1920, 1080, 1440), (1920, 1080));
    assert_eq!(fit(0, 0, 1080), (1920, 1080));
    assert_eq!(fit(3840, 2160, 0), (3840, 2160));
}
