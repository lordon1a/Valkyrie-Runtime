//! Windows'tan okunan süreç bilgileri: RAM kullanımı, thread sayısı, güvenli bellek okuma.

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};

/// Sürecin çalışma kümesi (working set), byte.
pub fn ram_used_bytes() -> Option<u64> {
    let mut c: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (ok != 0).then_some(c.WorkingSetSize as u64)
}

/// Bu süreçteki thread sayısı.
pub fn thread_count() -> Option<u32> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let pid = GetCurrentProcessId();
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut n = 0;
        let mut more = Thread32First(snap, &mut e) != 0;
        while more {
            n += (e.th32OwnerProcessID == pid) as u32;
            more = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
        Some(n)
    }
}

/// Kendi adres uzayımızdan okuma; adres haritalı değilse çökmeden `false` döner.
pub fn read(addr: u64, out: &mut [u8]) -> bool {
    let mut got = 0usize;
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), addr as *const _, out.as_mut_ptr().cast(), out.len(), &mut got)
    };
    ok != 0 && got == out.len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn process_facts() {
        assert!(super::ram_used_bytes().unwrap() > 0);
        assert!(super::thread_count().unwrap() >= 1);
        let v: u32 = 0xDEADBEEF;
        let mut b = [0u8; 4];
        assert!(super::read(&v as *const u32 as u64, &mut b));
        assert_eq!(u32::from_le_bytes(b), 0xDEADBEEF);
        assert!(!super::read(0x10, &mut b)); // haritasız sayfa: hata değil, false
    }
}
