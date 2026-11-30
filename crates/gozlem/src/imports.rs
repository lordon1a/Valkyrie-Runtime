//! Import izleyici. Tablo `k0_harita/imports.json`'dan bir kez yüklenir; sonra her çağrı
//! yalnız iki atomik işlem yapar (sayaç + son dönüş değeri).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Implemented,
    StubSafe,
    Unknown,
}

impl Status {
    fn from_u8(v: u8) -> Status {
        match v {
            0 => Status::Implemented,
            1 => Status::StubSafe,
            _ => Status::Unknown,
        }
    }
    fn to_u8(self) -> u8 {
        match self {
            Status::Implemented => 0,
            Status::StubSafe => 1,
            Status::Unknown => 2,
        }
    }
}

/// imports.json'daki bir satırın bizim kullandığımız alanları.
#[derive(Deserialize)]
struct Row {
    dll: String,
    name: Option<String>,
    ordinal: Option<u32>,
    iat_va: String,
    class: String,
    layer: String,
    contract: String,
    status: Status,
    #[serde(default)]
    reference: Reference,
}

#[derive(Deserialize, Default)]
struct Reference {
    #[serde(default)]
    native_runtime: String,
}

#[derive(Deserialize)]
struct File {
    imports: Vec<Row>,
}

pub struct Entry {
    pub dll: String,
    /// Ad; ordinal ile alınanlarda "#<ordinal>".
    pub name: String,
    pub iat_va: u64,
    pub class: String,
    pub layer: String,
    /// K0: sözleşme biliniyor mu.
    pub contract_known: bool,
    /// K0 incelemesinde eski tabanın cevabı "sahte" (sabit/eksik davranış) bulundu.
    pub reference_stub: bool,
    status: AtomicU8,
    calls: AtomicU64,
    last_ret: AtomicU64,
    ret_seen: AtomicBool,
}

impl Entry {
    pub fn status(&self) -> Status {
        Status::from_u8(self.status.load(Relaxed))
    }
    pub fn calls(&self) -> u64 {
        self.calls.load(Relaxed)
    }
    /// Son dönüş değeri; hiç kaydedilmediyse None (sayaç thunk'ları dönüşü görmez).
    pub fn last_ret(&self) -> Option<u64> {
        self.ret_seen.load(Relaxed).then(|| self.last_ret.load(Relaxed))
    }
}

pub struct Table {
    pub entries: Vec<Entry>,
    /// Tabloda olmayan (exe dışındaki, örn. oyunun kendi DLL'lerinin) bağlanamamış import çağrıları.
    unlisted: Mutex<HashMap<(String, String), u64>>,
}

/// Raporlanan bir satır (çağrılmış STUB_SAFE / UNKNOWN importlar).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Called {
    pub dll: String,
    pub name: String,
    pub status: Status,
    pub calls: u64,
    pub last_ret: Option<u64>,
    /// Exe'nin import tablosunda değil (oyunun bir DLL'inin importu).
    pub unlisted: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Summary {
    pub total: usize,
    pub implemented: usize,
    pub stub_safe: usize,
    pub unknown: usize,
    pub contract_unknown: usize,
    pub calls_total: u64,
    pub unknown_called: usize,
    pub stub_called: usize,
}

impl Table {
    pub fn from_json(text: &str) -> Result<Table, String> {
        let f: File = serde_json::from_str(text).map_err(|e| format!("imports.json okunamadı: {e}"))?;
        let mut entries = Vec::with_capacity(f.imports.len());
        for r in f.imports {
            let name = match (r.ordinal, r.name) {
                (Some(o), _) => format!("#{o}"),
                (None, Some(n)) => n,
                (None, None) => return Err(format!("{}: adı ve ordinali olmayan import", r.dll)),
            };
            let iat_va = u64::from_str_radix(r.iat_va.trim_start_matches("0x"), 16)
                .map_err(|e| format!("{}!{name}: iat_va '{}' okunamadı: {e}", r.dll, r.iat_va))?;
            entries.push(Entry {
                dll: r.dll,
                name,
                iat_va,
                class: r.class,
                layer: r.layer,
                contract_known: r.contract == "KNOWN",
                reference_stub: r.reference.native_runtime == "sahte",
                status: AtomicU8::new(r.status.to_u8()),
                calls: AtomicU64::new(0),
                last_ret: AtomicU64::new(0),
                ret_seen: AtomicBool::new(false),
            });
        }
        Ok(Table { entries, unlisted: Mutex::new(HashMap::new()) })
    }

    /// Sayaç thunk'ı için: bu importun çağrı sayacının adresi (tablo süreç boyunca yaşar).
    pub fn calls_ptr(&self, id: usize) -> *const AtomicU64 {
        &self.entries[id].calls
    }

    /// Exe'nin tablosunda olmayan, bağlanamamış bir importun çağrısı (bilinmeyen sayılır).
    pub fn record_unlisted(&self, dll: &str, name: &str) {
        *self.unlisted.lock().unwrap_or_else(|e| e.into_inner()).entry((dll.to_string(), name.to_string())).or_insert(0) += 1;
    }

    pub fn load(path: &std::path::Path) -> Result<Table, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Table::from_json(&text)
    }

    /// DLL (büyük/küçük harf duyarsız) ve ad ile kimlik. Bağlama anında bir kez çağrılır.
    pub fn id(&self, dll: &str, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.dll.eq_ignore_ascii_case(dll) && e.name == name)
    }

    pub fn set_status(&self, id: usize, s: Status) {
        self.entries[id].status.store(s.to_u8(), Relaxed);
    }

    /// Sıcak yol: bir çağrı ve dönüş değeri. Dosya G/Ç yok.
    #[inline]
    pub fn record(&self, id: usize, ret: u64) {
        let e = &self.entries[id];
        e.calls.fetch_add(1, Relaxed);
        e.last_ret.store(ret, Relaxed);
        e.ret_seen.store(true, Relaxed);
    }

    pub fn summary(&self) -> Summary {
        let mut s = Summary { total: self.entries.len(), ..Default::default() };
        for e in &self.entries {
            let c = e.calls();
            s.calls_total += c;
            if !e.contract_known {
                s.contract_unknown += 1;
            }
            match e.status() {
                Status::Implemented => s.implemented += 1,
                Status::StubSafe => {
                    s.stub_safe += 1;
                    s.stub_called += (c > 0) as usize;
                }
                Status::Unknown => {
                    s.unknown += 1;
                    s.unknown_called += (c > 0) as usize;
                }
            }
        }
        for c in self.unlisted.lock().unwrap_or_else(|e| e.into_inner()).values() {
            s.calls_total += c;
            s.unknown_called += 1;
        }
        s
    }

    /// Çağrılmış STUB_SAFE ve UNKNOWN importlar, çağrı sayısına göre azalan (rota §2.1.2).
    pub fn called_not_implemented(&self) -> Vec<Called> {
        let mut v: Vec<Called> = self
            .entries
            .iter()
            .filter(|e| e.status() != Status::Implemented && e.calls() > 0)
            .map(|e| Called { dll: e.dll.clone(), name: e.name.clone(), status: e.status(), calls: e.calls(), last_ret: e.last_ret(), unlisted: false })
            .collect();
        for ((dll, name), &calls) in self.unlisted.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            v.push(Called { dll: dll.clone(), name: name.clone(), status: Status::Unknown, calls, last_ret: None, unlisted: true });
        }
        v.sort_by(|a, b| b.calls.cmp(&a.calls).then_with(|| a.name.cmp(&b.name)));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"imports":[
      {"dll":"KERNEL32.dll","name":"CreateThread","ordinal":null,"iat_va":"0x1000","class":"WindowsSDK/CRT","layer":"K1","contract":"KNOWN","status":"UNKNOWN"},
      {"dll":"WS2_32.dll","name":"WSAStartup","ordinal":115,"iat_va":"0x1008","class":"WindowsSDK/CRT","layer":"K1","contract":"KNOWN","status":"UNKNOWN"},
      {"dll":"xg.dll","name":"XGThing","ordinal":null,"iat_va":"0x1010","class":"GDK","layer":"K4","contract":"UNKNOWN","status":"STUB_SAFE"}
    ]}"#;

    #[test]
    fn ordinal_imports_are_keyed_by_ordinal() {
        let t = Table::from_json(SAMPLE).unwrap();
        assert_eq!(t.id("ws2_32.dll", "#115"), Some(1));
        assert_eq!(t.id("WS2_32.dll", "WSAStartup"), None);
        assert_eq!(t.entries[1].iat_va, 0x1008);
    }

    #[test]
    fn counts_and_sorted_report() {
        let t = Table::from_json(SAMPLE).unwrap();
        let ct = t.id("kernel32.dll", "CreateThread").unwrap();
        t.set_status(ct, Status::Implemented);
        for _ in 0..3 {
            t.record(1, 0);
        }
        t.record(2, 0x8000_4001);
        t.record(ct, 7);
        let s = t.summary();
        assert_eq!((s.total, s.implemented, s.stub_safe, s.unknown), (3, 1, 1, 1));
        assert_eq!((s.calls_total, s.unknown_called, s.stub_called, s.contract_unknown), (5, 1, 1, 1));
        let c = t.called_not_implemented();
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].name.as_str(), c[0].calls), ("#115", 3));
        assert_eq!((c[1].name.as_str(), c[1].last_ret), ("XGThing", Some(0x8000_4001)));
    }

    #[test]
    fn counter_pointer_and_unlisted() {
        let t = Table::from_json(SAMPLE).unwrap();
        // Sayaç thunk'ının yaptığı: adrese doğrudan atomik artış, dönüş görülmez.
        unsafe { &*t.calls_ptr(0) }.fetch_add(4, Relaxed);
        assert_eq!(t.entries[0].calls(), 4);
        assert_eq!(t.entries[0].last_ret(), None);
        t.record_unlisted("game.dll", "Foo");
        t.record_unlisted("game.dll", "Foo");
        let s = t.summary();
        assert_eq!((s.unknown_called, s.calls_total), (2, 6));
        let c = t.called_not_implemented();
        let u = c.iter().find(|c| c.unlisted).unwrap();
        assert_eq!((u.dll.as_str(), u.calls), ("game.dll", 2));
    }

    #[test]
    fn bad_va_is_an_error_not_a_zero() {
        let bad = SAMPLE.replace("0x1000", "zz");
        assert!(Table::from_json(&bad).is_err());
    }
}
