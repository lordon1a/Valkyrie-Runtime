//! Oyun değişkeni okuyucu (rota §2.1.4).
//!
//! Adresler `k0_harita/watch_addrs.json`'dan gelir. Adresi henüz bilinmeyen değişken (`va: null`)
//! listede durur ve raporda "adres yok" yazar; tahminle doldurulmaz. Okuma `ReadProcessMemory`
//! ile yapılır: sayfa haritalı değilse çökme yerine "okunamadı" yazılır.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    U8,
    U32,
    U64,
    F32,
    F32x3,
}

impl Kind {
    fn size(self) -> usize {
        match self {
            Kind::U8 => 1,
            Kind::U32 | Kind::F32 => 4,
            Kind::U64 => 8,
            Kind::F32x3 => 12,
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct Var {
    pub name: String,
    /// Mutlak sanal adres ("0x..."), bilinmiyorsa null.
    pub va: Option<String>,
    pub kind: Kind,
    /// Adresin kaynağı: LEDGER kodu (X-...) ya da "[DOĞRULANMADI]".
    pub source: String,
}

#[derive(Deserialize)]
struct File {
    watch: Vec<Var>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "state", content = "value", rename_all = "snake_case")]
pub enum Reading {
    NoAddress,
    Unreadable,
    Int(u64),
    Float(f64),
    Vec3([f64; 3]),
}

impl std::fmt::Display for Reading {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Reading::NoAddress => write!(f, "adres-yok"),
            Reading::Unreadable => write!(f, "okunamadı"),
            Reading::Int(v) => write!(f, "{v}"),
            Reading::Float(v) => write!(f, "{v:.3}"),
            Reading::Vec3([x, y, z]) => write!(f, "({x:.2},{y:.2},{z:.2})"),
        }
    }
}

pub struct Watcher {
    vars: Vec<(Var, Option<u64>)>,
}

impl Watcher {
    pub fn from_json(text: &str) -> Result<Watcher, String> {
        let f: File = serde_json::from_str(text).map_err(|e| format!("watch_addrs.json okunamadı: {e}"))?;
        let mut vars = Vec::new();
        for v in f.watch {
            let va = match &v.va {
                None => None,
                Some(s) => Some(
                    u64::from_str_radix(s.trim_start_matches("0x"), 16)
                        .map_err(|e| format!("{}: va '{s}' okunamadı: {e}", v.name))?,
                ),
            };
            vars.push((v, va));
        }
        Ok(Watcher { vars })
    }

    pub fn load(path: &std::path::Path) -> Result<Watcher, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Watcher::from_json(&text)
    }

    /// Test ve araçlar için: adresi doğrudan verilmiş değişken ekler.
    pub fn add(&mut self, name: &str, va: u64, kind: Kind, source: &str) {
        self.vars.push((Var { name: name.into(), va: Some(format!("0x{va:x}")), kind, source: source.into() }, Some(va)));
    }

    pub fn read_all(&self) -> Vec<(String, Reading)> {
        self.vars.iter().map(|(v, va)| (v.name.clone(), read_one(*va, v.kind))).collect()
    }

    pub fn vars(&self) -> impl Iterator<Item = &Var> {
        self.vars.iter().map(|(v, _)| v)
    }
}

fn read_one(va: Option<u64>, kind: Kind) -> Reading {
    let Some(va) = va else { return Reading::NoAddress };
    let mut b = [0u8; 12];
    let b = &mut b[..kind.size()];
    if !crate::sys::read(va, b) {
        return Reading::Unreadable;
    }
    let f32_at = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as f64;
    match kind {
        Kind::U8 => Reading::Int(b[0] as u64),
        Kind::U32 => Reading::Int(u32::from_le_bytes(b[..4].try_into().unwrap()) as u64),
        Kind::U64 => Reading::Int(u64::from_le_bytes(b[..8].try_into().unwrap())),
        Kind::F32 => Reading::Float(f32_at(0)),
        Kind::F32x3 => Reading::Vec3([f32_at(0), f32_at(4), f32_at(8)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_own_memory_and_marks_missing() {
        let mut w = Watcher::from_json(
            r#"{"watch":[{"name":"load_percent","va":null,"kind":"u8","source":"[DOĞRULANMADI]"},
                         {"name":"bos","va":"0x10","kind":"u32","source":"test"}]}"#,
        )
        .unwrap();
        let pos: [f32; 3] = [1.5, -2.0, 30.25];
        let pct: u8 = 42;
        w.add("player_pos", pos.as_ptr() as u64, Kind::F32x3, "test");
        w.add("pct", &pct as *const u8 as u64, Kind::U8, "test");
        let r = w.read_all();
        assert_eq!(r[0].1, Reading::NoAddress);
        assert_eq!(r[1].1, Reading::Unreadable);
        assert_eq!(r[2].1, Reading::Vec3([1.5, -2.0, 30.25]));
        assert_eq!(r[3].1, Reading::Int(42));
    }
}
