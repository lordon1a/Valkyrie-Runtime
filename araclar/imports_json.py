"""K0: 02_import_matrix.csv + exe'nin PE import tablosu -> k0_harita/imports.json

Kullanım:
  python -I imports_json.py <exe> <02_import_matrix.csv> <çıktı imports.json>

Her satır PE'den okunan sırayla eşleştirilir; CSV'de olmayan ya da PE'de olmayan satır
hata sayılır (sessizce atlanmaz, sonunda sayılır, çıkış kodu 1).

Alanlar:
  contract  KNOWN | UNKNOWN   K0 kapısı: fonksiyonun sözleşmesi (başlık/ledger) biliniyor mu
  status    IMPLEMENTED | STUB_SAFE | UNKNOWN   bizim runtime'ımızdaki durum; başlangıçta UNKNOWN,
            bağlayıcı (K1) yazdıkça değişir
"""
import csv
import json
import sys

import pefile


def classify(header: str) -> str:
    h = header.upper()
    if "UNDOC" in h:
        return "UNDOC_XBOX"
    if h.startswith(("WINDOWS SDK", "CRT", "MSVC ")):
        return "WindowsSDK/CRT"
    if "GDK" in h:
        return "GDK"
    return "DİĞER"


def main() -> int:
    exe, csv_path, out = sys.argv[1:4]
    pe = pefile.PE(exe, fast_load=True)
    pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]])
    pe_rows = []
    for d in pe.DIRECTORY_ENTRY_IMPORT:
        dll = d.dll.decode()
        for imp in d.imports:
            pe_rows.append({
                "dll": dll,
                "name": imp.name.decode() if imp.name else None,
                "ordinal": imp.ordinal if imp.import_by_ordinal else None,
                "iat_va": f"0x{imp.address:x}",
            })

    with open(csv_path, encoding="utf-8-sig", newline="") as f:
        rows = list(csv.DictReader(f))
    by_key = {}
    for r in rows:
        by_key.setdefault((r["DLL"].lower(), r["Fonksiyon"]), []).append(r)

    out_rows, missing = [], []
    for p in pe_rows:
        # Ordinal ile alınan importlar (ör. WS2_32) CSV'de "#<ordinal>" olarak durur;
        # pefile bunlara bilinen tablodan ad da verir, anahtar yine ordinal olmalı.
        key = (p["dll"].lower(), f"#{p['ordinal']}" if p["ordinal"] is not None else p["name"])
        hits = by_key.get(key)
        if not hits:
            missing.append(key)
            continue
        r = hits.pop(0)
        header = r["GDK Başlığı"].strip()
        unknown = (not header) or "BİLİNMEYEN" in header
        out_rows.append({
            **p,
            "class": classify(header),
            "gdk_header": header,
            "layer": r["Hedef Katman (K1-K9)"],
            "contract": "UNKNOWN" if unknown else "KNOWN",
            "reference": {
                "native_runtime": r["native-runtime Durumu (yazıldı/sahte/eksik)"],
                "vw_runtime": r["vw-runtime Durumu"],
            },
            "status": "UNKNOWN",
            "note": r["Not"],
        })
    leftover = sum(len(v) for v in by_key.values())

    by_class = {}
    for r in out_rows:
        by_class[r["class"]] = by_class.get(r["class"], 0) + 1
    summary = {
        "pe_dll_count": len(pe.DIRECTORY_ENTRY_IMPORT),
        "pe_import_count": len(pe_rows),
        "matched": len(out_rows),
        "pe_rows_missing_in_csv": len(missing),
        "csv_rows_missing_in_pe": leftover,
        "contract_unknown": sum(r["contract"] == "UNKNOWN" for r in out_rows),
        "by_class": by_class,
    }

    with open(out, "w", encoding="utf-8", newline="\n") as f:
        json.dump({"summary": summary, "imports": out_rows}, f, ensure_ascii=False, indent=1)
    print(json.dumps(summary, ensure_ascii=False))
    for k in missing[:20]:
        print("PE'de var, CSV'de yok:", k)
    return 0 if not missing and not leftover else 1


if __name__ == "__main__":
    sys.exit(main())
