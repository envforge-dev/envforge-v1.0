#!/usr/bin/env bash
# Linux x86-64. External tools are supplied as absolute paths.
set -euo pipefail
export LC_ALL=C
forge=$(realpath "${1:?EnvForge binary}")
pixi=$(realpath "${2:?Pixi binary}")
hyperfine=$(realpath "${3:?Hyperfine binary}")
output=$(realpath -m "${4:?output JSON}")
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
unset ENVFORGE_CACHE_DIR PIXI_OFFLINE PIXI_LOCKED PIXI_FROZEN
export RATTLER_CACHE_DIR="$root/cache"
export XDG_CACHE_HOME="$root/xdg-cache" XDG_CONFIG_HOME="$root/xdg-config"
export PIXI_NO_CONFIG=true PIXI_NO_PROGRESS=true NO_COLOR=1
mkdir -p "$root"/{forge,pixi,channel/linux-64,channel/noarch,payload}
cd "$root"

printf '#!/bin/sh\nset -eu\nbase=$(dirname "$0")/../share/envforge-bench\ncat "$base/core" "$base/helper"\n' > payload/benchmark
printf 'core 2.0.0\n' > payload/core
printf 'helper 1.0.0\n' > payload/helper
chmod 755 payload/benchmark
# A real host executable is carried as payload, as are the fixture script and data.
cp /bin/bash payload/runtime
for subdir in linux-64 noarch; do
    jq -n --arg subdir "$subdir" '{info:{subdir:$subdir},packages:{},"packages.conda":{},repodata_version:1}' \
        > "channel/$subdir/repodata.json"
done
package() {
    local name=$1 version=$2 dependency=$3 archive="$1-$2-0.tar.bz2"
    local pkg="$root/forge/registry/linux-x86_64/$name/$version" conda="$root/conda-package"
    mkdir -p "$pkg/bin" "$conda/info"
    printf '%s' "$dependency" > "$pkg/deps.txt"
    local conda_dep="" file=""
    case "$name" in
        bench-app) file=bin/benchmark; cp payload/benchmark "$pkg/$file"
            conda_dep="${dependency/=/ ==}" ;;
        bench-core) file=share/envforge-bench/core; mkdir -p "$pkg/share/envforge-bench"
            printf 'core %s\n' "$version" > "$pkg/$file" ;;
        bench-helper) file=share/envforge-bench/helper; mkdir -p "$pkg/share/envforge-bench"
            cp payload/helper "$pkg/$file" ;;
        bench-runtime) file=bin/runtime; cp payload/runtime "$pkg/$file" ;;
    esac
    mkdir -p "$conda/$(dirname "$file")"
    cp -p "$pkg/$file" "$conda/$file"
    printf '%s\n' "$file" > "$conda/info/files"
    jq -n --arg n "$name" --arg v "$version" --arg dep "$conda_dep" \
        '{name:$n,version:$v,build:"0",build_number:0,subdir:"linux-64",arch:"x86_64",platform:"linux",depends:([$dep]|map(select(length>0)))}' \
        > "$conda/info/index.json"
    tar -cjf "channel/linux-64/$archive" -C "$conda" info "${file%%/*}"
    local repodata=channel/linux-64/repodata.json
    jq --arg file "$archive" --arg sha "$(sha256sum "channel/linux-64/$archive" | cut -d' ' -f1)" \
        --argjson size "$(stat -c %s "channel/linux-64/$archive")" --slurpfile record "$conda/info/index.json" \
        '.packages[$file]=($record[0] + {sha256:$sha,size:$size})' "$repodata" > "$repodata.next"
    mv "$repodata.next" "$repodata"
    rm -r -- "$conda"
}
package bench-app 2.0.0 bench-core=3.0.0
package bench-app 1.0.0 bench-core=2.0.0
package bench-core 3.0.0 ''
package bench-core 2.0.0 ''
package bench-core 1.0.0 ''
package bench-helper 1.0.0 ''
package bench-runtime 1.0.0 ''

cat > forge/envforge.toml <<'MANIFEST'
[dependencies]
bench-app = "*"
bench-core = ">=1.0.0,<3.0.0"
bench-helper = "1.0.0"
bench-runtime = "1.0.0"
MANIFEST
cat > pixi/pixi.toml <<MANIFEST
[workspace]
name = "envforge-benchmark"
channels = ["file://$root/channel"]
platforms = ["linux-64"]

[dependencies]
bench-app = "*"
bench-core = ">=1.0.0,<3.0.0"
bench-helper = "==1.0.0"
bench-runtime = "==1.0.0"
MANIFEST

cat > invoke <<'WRAPPER'
#!/usr/bin/env bash
set -euo pipefail
tool=$1
shift
cd "$BENCH_ROOT/$tool"
if [[ $tool == forge ]]; then binary=$BENCH_FORGE; else binary=$BENCH_PIXI; fi
exec "$binary" "$@"
WRAPPER
chmod 755 invoke
export BENCH_ROOT="$root" BENCH_FORGE="$forge" BENCH_PIXI="$pixi"
invoke="$root/invoke"

mkdir -p "$RATTLER_CACHE_DIR"
"$invoke" forge lock
"$invoke" pixi lock
"$invoke" forge install
"$invoke" pixi install --locked
forge_prefix=$(find forge/.envforge -maxdepth 1 -type d -name 'env-*')
pixi_prefix=pixi/.pixi/envs/default
verify() {
    local prefix=$1
    cmp "payload/benchmark" "$prefix/bin/benchmark"
    cmp "payload/runtime" "$prefix/bin/runtime"
    cmp "payload/core" "$prefix/share/envforge-bench/core"
    cmp "payload/helper" "$prefix/share/envforge-bench/helper"
    test -x "$prefix/bin/benchmark" && test -x "$prefix/bin/runtime"
    cmp <(cat payload/core payload/helper) <("$prefix/bin/benchmark")
}
printf '%s\n' 'bench-app 1.0.0' 'bench-core 2.0.0' 'bench-helper 1.0.0' 'bench-runtime 1.0.0' > expected
verify_versions() {
    if [[ $1 == forge ]]; then
        awk '/^package / {print $2, $3}' forge/envforge.lock | sort | cmp expected -
    else
        jq -r '[.name,.version] | join(" ")' "$pixi_prefix"/conda-meta/*.json | sort | cmp expected -
    fi
}
verify_versions forge
verify_versions pixi
verify "$forge_prefix"
verify "$pixi_prefix"
"$invoke" forge doctor
capsule_sha=$("$invoke" forge capsule-export "$root/workspace.efcap")

common=(--runs 12 --warmup 3)
# Two blocks alternate the first tool halfway through to reduce order bias.
for block in 1 2; do
    for workload in startup resolve cold warm capsule; do
        case "$workload" in
            startup) a="$forge --version"; b="$pixi --version"; prep=() ;;
            resolve) a="$invoke forge lock"; b="$invoke pixi lock"
                prep=(--prepare "rm -f '$root/forge/envforge.lock' '$root/pixi/pixi.lock'") ;;
            cold) a="$invoke forge install"; b="$invoke pixi install --locked"
                prep=(--prepare "rm -rf '$root/forge/.envforge' '$root/pixi/.pixi' '$root/cache' '$root/xdg-cache'") ;;
            warm) a="$invoke forge install"; b="$invoke pixi install --locked"; prep=() ;;
            capsule) a="$invoke forge capsule-restore '$root/workspace.efcap' $capsule_sha '$root/restored'"
                b=""; prep=(--prepare "rm -rf '$root/restored'") ;;
        esac
        if [[ -z $b ]]; then commands=(-n EnvForge "$a")
        elif [[ $block == 1 ]]; then commands=(-n EnvForge "$a" -n Pixi "$b")
        else commands=(-n Pixi "$b" -n EnvForge "$a"); fi
        if [[ $workload == capsule ]]; then mv forge/registry "$root/registry-away"; fi
        "$hyperfine" "${common[@]}" --shell none "${prep[@]}" "${commands[@]}" \
            --export-json "$workload-$block.json"
        if [[ $workload == capsule ]]; then mv "$root/registry-away" forge/registry; fi
        if [[ $workload == resolve ]]; then
            "$invoke" forge lock
            "$invoke" pixi lock
        fi
        # Cold preparation deletes both prefixes. Restore them for the warm run.
        if [[ $workload == cold ]]; then
            if [[ $block == 1 ]]; then verify "$pixi_prefix"; verify_versions pixi
            else verify "$forge_prefix"; verify_versions forge; fi
            "$invoke" forge install
            "$invoke" pixi install --locked
        fi
        if [[ $workload == cold || $workload == warm ]]; then
            verify "$forge_prefix"
            verify "$pixi_prefix"
            verify_versions forge
            verify_versions pixi
        fi
    done
done
verify "$(find restored/.envforge -maxdepth 1 -type d -name 'env-*')"
cmp forge/envforge.lock restored/envforge.lock

# Keep each tool's store and environment together for hard-link deduplication.
disk() { du "$@" -c -B1 | tail -n1 | cut -f1; }
jq -n \
    --arg os "$(uname -srmo)" --arg cpu "$(awk -F ': ' '/^model name/ {print $2;exit}' /proc/cpuinfo)" \
    --arg filesystem "$(stat -f -c %T .)" \
    --argjson cpus "$(nproc)" --arg forge_version "$("$forge" --version)" \
    --arg pixi_version "$("$pixi" --version)" --arg hyperfine_version "$("$hyperfine" --version)" \
    --arg forge_sha "$(sha256sum "$forge" | cut -d' ' -f1)" --arg pixi_sha "$(sha256sum "$pixi" | cut -d' ' -f1)" \
    --arg hf_sha "$(sha256sum "$hyperfine" | cut -d' ' -f1)" \
    --argjson forge_exe "$(stat -c %s "$forge")" --argjson pixi_exe "$(stat -c %s "$pixi")" \
    --argjson forge_disk "$(disk forge/registry "$forge_prefix")" \
    --argjson pixi_disk "$(disk channel "$RATTLER_CACHE_DIR" "$pixi_prefix")" \
    --argjson forge_env "$(disk "$forge_prefix")" --argjson pixi_env "$(disk "$pixi_prefix")" \
    --argjson capsule "$(stat -c %s workspace.efcap)" \
    '{host:{os:$os,cpu:$cpu,logical_cpus:$cpus,fixture_filesystem:$filesystem},versions:{envforge:$forge_version,pixi:$pixi_version,hyperfine:$hyperfine_version},
      binary_sha256:{envforge:$forge_sha,pixi:$pixi_sha,hyperfine:$hf_sha},executable_bytes:{envforge:$forge_exe,pixi:$pixi_exe},
      disk_allocated_bytes:{envforge:{environment:$forge_env,environment_and_local_repository:$forge_disk},
        pixi:{environment:$pixi_env,environment_and_local_repository_and_cache:$pixi_disk}},
      offline_artifact_bytes:{envforge:$capsule,pixi:null}}' > metadata.json
(
    for workload in startup resolve cold warm capsule; do
        jq -s --arg workload "$workload" '{workload:$workload,hyperfine:.,
          pixi_status:(if $workload=="capsule" then "N/A: no equivalent single-artifact restore measured" else "measured" end)}' \
          "$workload-1.json" "$workload-2.json"
    done
) | jq -s --slurpfile meta metadata.json \
    '$meta[0] + {fixture_verification:"exact package versions, payload bytes, executable flags and output matched",
      methodology:{blocks:2,measured_runs_per_block:12,warmups_per_block:3,tool_order_reversed:true},
      not_comparable:{remote_cold_install:"N/A: native distribution and verification flows differ",
        pixi_offline_capsule_restore:"N/A: no equivalent single-artifact restore measured"},
      workloads:.}' \
    > "$output"
