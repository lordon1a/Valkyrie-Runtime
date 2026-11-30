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
( tail -n +1 -f $R/logs/$AD.stdout | grep -a --line-buffered "^OLAY" ) &
IZLE=$!
env RT_IMPORTS='C:\CLLL\.calisma\yeni-runtime\k0_harita\imports.json' RT_WATCH='C:\CLLL\.calisma\yeni-runtime\k0_harita\watch_addrs.json' \
    RT_RUNS='C:\CLLL\.calisma\nr-run' RT_GATE=K1 RT_VARIABLE="$DEGISKEN" RT_RUN_SECONDS="$SURE" \
    VICTORY_GAME='C:\Users\lordo\Downloads\GTA6.Xbox.v1.0.2.1' \
    VICTORY_SITES='C:\CLLL\.calisma\native-runtime-notes\sites' \
    VICTORY_LOGS='C:\CLLL\.calisma\nr-run\logs' VICTORY_STORAGE='C:\CLLL\.calisma\nr-run\storage' \
    VICTORY_CACHE='C:\CLLL\.calisma\nr-run\cache' VICTORY_ENGINE_CACHE='C:\CLLL\.calisma\nr-run\native-cache-x' \
    VICTORY_OVERLAY=0 VICTORY_DXC='C:\CLLL\.calisma\xcl_tools\dxc\bin\x64' VICTORY_SHADERS=engine \
    VICTORY_MEM_POOL_IN_PC=1 VICTORY_STREAM_CONVERTER=0 VICTORY_RT_OFF=1 \
    VICTORY_UNWRITTEN=continue VICTORY_MISSING_PROGRAMS=skip \
    VICTORY_KEYS_FILE='C:\CLLL\.calisma\nr-run\input\keys.txt' VICTORY_RUN=$AD \
    "$@" "$EXE" > $R/logs/$AD.stdout 2>&1
KOD=$?; sleep 1; kill $IZLE 2>/dev/null; pkill -f "tail -n +1 -f $R/logs/$AD.stdout" 2>/dev/null
echo "kapandı exit $KOD ($AD)"
grep -aE "^(STOP|CRASH|PANIC)|panicked at|gozlem: rapor" $R/logs/$AD.log | cut -c1-250 | head -8
