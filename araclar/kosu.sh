#!/usr/bin/env bash
# yeni-runtime koşusu. Kullanım: kosu.sh <saniye> "<tek değişken>" [ek ENV=değer ...]
# Örnek: kosu.sh 600 "taban: eski yol + gozlem sayaçları"
# Rapor: C:\CLLL\.calisma\nr-run\run_XXXX\ (report.json, report.md, heartbeat.log)
set -u
SURE=${1:?saniye}; DEGISKEN=${2:?tek değişken}; shift 2
R=/c/CLLL/.calisma/nr-run
EXE=/c/CLLL/.calisma/yeni-runtime/target/diag/yeni-runtime.exe
[ -x "$EXE" ] || { echo "derleme yok: $EXE"; exit 1; }
head -1 $R/native-cache-x/shader/index.tsv >/dev/null 2>&1 || { echo "shader cache yok: $R/native-cache-x"; exit 1; }
mkdir -p $R/logs $R/storage $R/cache $R/input; : > $R/input/keys.txt
AD=yr-$(date +%m%d-%H%M)
cd $R
: > $R/logs/$AD.stdout
# Olaylar (bellek eşiği, D3D hatası, GPU kaybı, çökme) anında konsola:
( tail -n +1 --pid=$$ -f $R/logs/$AD.stdout 2>/dev/null | grep -a --line-buffered "^OLAY" ) &
IZLE=$!
# Dış ölçer (OLCER=0 kapatır): Windows'un sayaçlarıyla saniyede bir RAM, sayfalama, kartın belleği ve
# motorları -> logs/$AD.olcer.tsv. Süreç çıkınca kendisi biter.
if [ "${OLCER:-1}" != 0 ]; then
  python -I /c/CLLL/.calisma/yeni-runtime/araclar/olcer.py "$R/logs/$AD.olcer.tsv" >/dev/null 2>&1 &
fi
# Bellek defteri (DEFTER=0 kapatır; DEFTER=30,110 gibi saniyeler): her MB'ın sahibi ve RAM'deki payı
# -> logs/$AD.defter.txt.
if [ "${DEFTER:-30,100}" != 0 ]; then
  python -I /c/CLLL/.calisma/yeni-runtime/araclar/defter.py "$AD" "${DEFTER:-30,100}" >/dev/null 2>"$R/logs/$AD.defter.err" &
fi
# Otomatik Enter (OTO_ENTER=0 kapatır): ilk sahne Enter bekler. İlk kare logda görününce
# K1 profili (30.11): VICTORY_SERIES_S=1 (küçük konsol bütçeleri, sites/host.series-s.patches.txt) ve
# VICTORY_D3D_DEBUG=0 (debug katmanı kapalı). Geri almak: ek argüman VICTORY_SERIES_S=0 / VICTORY_D3D_DEBUG=1.
# Koşu boyunca 2,5 s'de bir Enter (tuş dosyası: VICTORY_KEYS_FILE, pencere odağı gerekmez).
if [ "${OTO_ENTER:-1}" != 0 ]; then
  ( until grep -aq "present [1-9]" $R/logs/$AD.log 2>/dev/null; do sleep 0.5 >/dev/null 2>&1; done
    # 01.12: başlık ekranı ilk kareden çok sonra geliyor; 15 s yetmiyordu (0204/0207 yükleyiciye girmedi).
    # Koşu boyunca 2.5 s'de bir basar (OTO_ENTER_SANIYE ile süre sınırlanır), süreç bitince durur.
    BIT=$(( $(date +%s) + ${OTO_ENTER_SANIYE:-$SURE} ))
    while [ $(date +%s) -lt $BIT ]; do echo "Enter:200" >> $R/input/keys.txt; sleep 2.5 >/dev/null 2>&1
      tasklist //FI "IMAGENAME eq yeni-runtime.exe" 2>/dev/null | grep -qi yeni-runtime || break; done ) >/dev/null 2>&1 &
  ENTER=$!
fi
# Dış bekçi (süreç içi bekçi de takılırsa): 3 s'de bir bakar.
# - heartbeat.log 25 s'dir değişmediyse (kalp atışı thread'i bile durmuş) ya da süre + 40 s geçtiyse: zorla kapat.
BASLA=$(date +%s); ONCEKI=$(ls -d $R/run_* 2>/dev/null | tail -1)
( while sleep 3 >/dev/null 2>&1; do
    tasklist //FI "IMAGENAME eq yeni-runtime.exe" 2>/dev/null | grep -qi yeni-runtime || { [ $(( $(date +%s) - BASLA )) -gt 20 ] && break; continue; }
    D=$(ls -d $R/run_* 2>/dev/null | tail -1); NEDEN=""
    if [ -n "$D" ] && [ "$D" != "$ONCEKI" ] && [ -f $D/heartbeat.log ]; then
      YAS=$(( $(date +%s) - $(stat -c %Y $D/heartbeat.log) )); [ $YAS -gt 25 ] && NEDEN="kalp atışı $YAS s'dir yok"
    fi
    [ $(( $(date +%s) - BASLA )) -gt $((SURE + 40)) ] && NEDEN="süre + 40 s geçti"
    if [ -n "$NEDEN" ]; then
      echo "OLAY [TAKILMA] dış bekçi: $NEDEN, süreç zorla kapatıldı" | tee -a $R/logs/$AD.stdout ${D:+$D/olaylar.log} >/dev/null
      echo "OLAY [TAKILMA] dış bekçi: $NEDEN, süreç zorla kapatıldı"
      taskkill //F //IM yeni-runtime.exe >/dev/null 2>&1; break
    fi
  done ) &
BEKCI=$!
env RT_IMPORTS='C:\CLLL\.calisma\yeni-runtime\k0_harita\imports.json' RT_WATCH='C:\CLLL\.calisma\yeni-runtime\k0_harita\watch_addrs.json' \
    RT_RUNS='C:\CLLL\.calisma\nr-run' RT_GATE=K1 RT_VARIABLE="$DEGISKEN" RT_RUN_SECONDS="$SURE" \
    VICTORY_GAME='C:\Users\lordo\Downloads\GTA6.Xbox.v1.0.2.1' \
    VICTORY_SITES='C:\CLLL\.calisma\yeni-runtime\sites' \
    VICTORY_LOGS='C:\CLLL\.calisma\nr-run\logs' VICTORY_STORAGE='C:\CLLL\.calisma\nr-run\storage' \
    VICTORY_CACHE='C:\CLLL\.calisma\nr-run\cache' VICTORY_ENGINE_CACHE='C:\CLLL\.calisma\nr-run\native-cache-x' \
    VICTORY_OVERLAY=0 VICTORY_DXC='C:\CLLL\.calisma\xcl_tools\dxc\bin\x64' VICTORY_SHADERS=engine \
    VICTORY_MEM_POOL_IN_PC=1 VICTORY_STREAM_CONVERTER=0 VICTORY_RT_OFF=1 \
    VICTORY_UNWRITTEN=continue VICTORY_MISSING_PROGRAMS=skip \
    VICTORY_SERIES_S=1 VICTORY_D3D_DEBUG=0 VICTORY_LOW_RAM=1 \
    VICTORY_KEYS_FILE='C:\CLLL\.calisma\nr-run\input\keys.txt' VICTORY_RUN=$AD \
    "$@" "$EXE" > $R/logs/$AD.stdout 2>&1
KOD=$?; sleep 1; kill $IZLE ${ENTER:-} $BEKCI 2>/dev/null; pkill -f "tail -n +1 -f $R/logs/$AD.stdout" 2>/dev/null
echo "kapandı exit $KOD ($AD)"
grep -aE "^(STOP|CRASH|PANIC)|panicked at|gozlem: rapor" $R/logs/$AD.log | cut -c1-250 | head -8
