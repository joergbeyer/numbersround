cat scripts/benchmark.sh
#!/usr/bin/env bash
set -euo pipefail

LC_ALL=C

FULL_RUN=0
OUT_FILE=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --full) FULL_RUN=1; shift ;;
        --out)  OUT_FILE="$2"; shift 2 ;;
        -h|--help)
            echo "Usage: $0 [--full] [--out FILE]"
            echo "  --full      Include rpn-naive on unsolvable_8 (~4.5 min)"
            echo "  --out FILE  Write Markdown report to FILE (default: stdout)"
            exit 0
            ;;
        *) echo "Unknown option: $1" >&2; exit 1 ;;
    esac
done

TMP_DIR="$(mktemp -d /tmp/numbersround-bench.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT
PGO_DIR="$TMP_DIR/pgo-data"
mkdir -p "$PGO_DIR"

LLVM_PROFDATA="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | awk '/host:/ {print $2}')/bin/llvm-profdata"
if [[ ! -x "$LLVM_PROFDATA" ]]; then
    echo "Error: llvm-profdata not found. Run: rustup component add llvm-tools" >&2
    exit 1
fi

log() { echo "[bench] $*" >&2; }

# Baut tests/solver_suite.rs mit den übergebenen Flags und kopiert das Test-Binary.
build_test_bin() {
    local dest="$1" rustflags="$2" lto="$3" cgu="$4"
    local bin_path

    bin_path="$(
        RUSTFLAGS="$rustflags" cargo test --release --test solver_suite --no-run \
            --message-format=json --quiet \
            --config "profile.release.lto=$lto" \
            --config "profile.release.codegen-units=$cgu" \
        | python3 -c '
import json, sys
for line in sys.stdin:
    msg = json.loads(line)
    if msg.get("reason") == "compiler-artifact" and msg.get("target", {}).get("name") == "solver_suite":
        exe = msg.get("executable")
        if exe:
            print(exe)
            break
'
    )"
    cp "$bin_path" "$dest"
}

# 1. Alle Build-Varianten erzeugen
log "Building default test binary..."
build_test_bin "$TMP_DIR/suite-default" "" "false" "16"

log "Building LTO + target-cpu=native test binary..."
build_test_bin "$TMP_DIR/suite-native" "-C target-cpu=native" '"fat"' "1"

log "Building instrumented test binary for PGO..."
build_test_bin "$TMP_DIR/suite-instr" "-C target-cpu=native -C profile-generate=$PGO_DIR" '"fat"' "1"

log "Running PGO training workload..."
"$TMP_DIR/suite-instr" pgo_training_workload --exact --ignored --quiet

"$LLVM_PROFDATA" merge -o "$PGO_DIR/merged.profdata" "$PGO_DIR"

log "Building PGO-optimized test binary..."
build_test_bin "$TMP_DIR/suite-pgo" "-C target-cpu=native -C profile-use=$PGO_DIR/merged.profdata" '"fat"' "1"

# Hilfsfunktion: extrahiert nur die Markdown-Tabellenzeilen aus dem Test-Output
run_table() {
    "$@" --exact --ignored --nocapture | grep '^|'
}

# 2. Report erzeugen
generate_report() {
    local cpu_model cores git_rev rust_ver
    cpu_model="$(awk -F': ' '/model name/{print $2; exit}' /proc/cpuinfo)"
    cores="$(nproc)"
    git_rev="$(git rev-parse --short HEAD 2>/dev/null || echo "unknown")"
    rust_ver="$(rustc --version)"

    cat <<EOF
# Numbers Round Benchmark Results

- **Date:** $(date -Iseconds)
- **Commit:** \`$git_rev\`
- **Rust:** \`$rust_ver\`
- **CPU:** $cpu_model ($cores threads)

## Part A: Scaling Matrix (default \`--release\`)

EOF

    log "Running scaling matrix (BENCH_FULL=$FULL_RUN)..."
    BENCH_FULL="$FULL_RUN" run_table "$TMP_DIR/suite-default" benchmark_scaling_cases

    cat <<EOF

## Part B: Compiler Optimization Impact (\`subset-dp\`)

| Build | Case | Runtime |
|---|---|---:|
EOF

    log "Running compiler comparison (default / lto+native / pgo)..."
    BENCH_LABEL="default"          run_table "$TMP_DIR/suite-default" benchmark_compiler_cases
    BENCH_LABEL="lto + native"     run_table "$TMP_DIR/suite-native"  benchmark_compiler_cases
    BENCH_LABEL="lto + native+PGO" run_table "$TMP_DIR/suite-pgo"     benchmark_compiler_cases

    # Peak RSS für den schwersten Fall (n=12) direkt via /usr/bin/time
    local rss_kb rss_mb
    rss_kb="$(/usr/bin/time -f "%M" -o /dev/stdout \
        "$TMP_DIR/suite-pgo" benchmark_compiler_cases --exact --ignored --quiet >/dev/null)"
    rss_mb="$(awk -v kb="$rss_kb" 'BEGIN { printf "%.1f MB", kb / 1024.0 }')"
    printf '\n- **Peak RSS (`unsolvable_12`, PGO build):** %s\n' "$rss_mb"
}

if [[ -n "$OUT_FILE" ]]; then
    generate_report > "$OUT_FILE"
    log "Report written to $OUT_FILE"
else
    generate_report
fi

