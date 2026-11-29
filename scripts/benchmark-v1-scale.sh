#!/usr/bin/env bash
# Linux x86-64. Supply the three benchmark binaries and the JSON destination.
set -euo pipefail
export LC_ALL=C PIXI_NO_CONFIG=true PIXI_NO_PROGRESS=true NO_COLOR=1
unset ENVFORGE_CACHE_DIR PIXI_OFFLINE PIXI_LOCKED PIXI_FROZEN
graph=${ENVFORGE_BENCH_GRAPH:-chain}
case "$graph" in
    chain) sizes=(10 50 100 500) ;;
    dag) sizes=(10 50 100 128) ;;
    *) printf 'Unknown benchmark graph: %s\n' "$graph" >&2; exit 2 ;;
esac
export FORGE_BIN=$(realpath "${1:?EnvForge binary}")
export PIXI_BIN=$(realpath "${2:?Pixi binary}")
hyperfine=$(realpath "${3:?Hyperfine binary}")
output=$(realpath -m "${4:?output JSON}")
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
export XDG_CACHE_HOME="$root/xdg-cache" XDG_CONFIG_HOME="$root/xdg-config"
head -c 8192 /bin/bash > "$root/base-payload"
cat > "$root/invoke" <<'WRAPPER'
#!/usr/bin/env bash
set -euo pipefail
root=$1 tool=$2 job=$3
if [[ $tool == forge ]]; then
    cd "$root/forge"
    case "$job" in
        resolve) exec "$FORGE_BIN" lock ;;
        compressed)
            (cd "$root/channel/linux-64" && sha256sum --quiet -c "$root/checksums")
            while IFS=$'\t' read -r name dep; do
                package="registry/linux-x86_64/$name/1.0.0"
                mkdir -p "$package/bin"
                printf '%s' "${dep//;/$'\n'}" > "$package/deps.txt"
                tar -xjf "$root/channel/linux-64/$name-1.0.0-0.tar.bz2" -C "$package" share
            done < "$root/packages"
            ;;
    esac
    exec "$FORGE_BIN" install
else
    cd "$root/pixi"
    if [[ $job == compressed ]]; then
        export RATTLER_CACHE_DIR="$root/cold-cache"
    else
        export RATTLER_CACHE_DIR="$root/primed-cache"
    fi
    case "$job" in
        resolve) exec "$PIXI_BIN" lock ;;
        unpacked) exec "$PIXI_BIN" install --locked --offline --no-hard-links --no-ref-links --no-symbolic-links ;;
        compressed) exec "$PIXI_BIN" install --locked --no-hard-links --no-ref-links --no-symbolic-links ;;
    esac
fi
WRAPPER
chmod 755 "$root/invoke"
invoke="$root/invoke"
results=()
for size in "${sizes[@]}"; do
    case_dir="$root/$size"
    mkdir -p "$case_dir"/{forge,pixi,native,channel/linux-64,channel/noarch,build}
    cd "$case_dir"
    : > packages
    : > checksums
    : > records
    : > expected
    : > expected-files
    previous=""
    for ((index=1; index<=size; index++)); do
        printf -v name 'chain-%04d' "$index"
        dep=""
        conda_dep=""
        if [[ $graph == dag ]]; then
            dependencies=()
            for child in "$((index * 2))" "$((index * 2 + 1))"; do
                if ((child <= size)); then dependencies+=("$child"); fi
            done
            if ((index < size && index * 2 + 1 < size)); then dependencies+=("$size"); fi
            for child in "${dependencies[@]}"; do
                printf -v dependency 'chain-%04d' "$child"
                dep+="${dep:+;}$dependency=1.0.0"
                conda_dep+="${conda_dep:+;}$dependency ==1.0.0"
            done
        elif [[ -n $previous ]]; then
            dep="$previous=1.0.0"
            conda_dep="$previous ==1.0.0"
        fi
        printf '%s\t%s\n' "$name" "$dep" >> packages
        printf '%s 1.0.0\n' "$name" >> expected
        payload="share/scale/$name"
        package="native/linux-x86_64/$name/1.0.0"
        mkdir -p "$package/bin" "$package/share/scale" build/share/scale build/info
        printf '%s' "${dep//;/$'\n'}" > "$package/deps.txt"
        { cat "$root/base-payload"; printf '%s\n' "$name"; } > "$package/$payload"
        cp "$package/$payload" "build/$payload"
        printf '%s\n' "$payload" > build/info/files
        jq -nc --arg name "$name" --arg dep "$conda_dep" \
            '{name:$name,version:"1.0.0",build:"0",build_number:0,subdir:"linux-64",arch:"x86_64",platform:"linux",depends:($dep|split(";")|map(select(length>0)))}' \
            > build/info/index.json
        archive="$name-1.0.0-0.tar.bz2"
        tar -cjf "channel/linux-64/$archive" -C build info share
        rm "build/$payload"
        (cd channel/linux-64 && sha256sum "$archive") >> checksums
        jq -c --arg filename "$archive" --arg hash "$(tail -1 checksums | cut -d' ' -f1)" \
            --argjson size "$(stat -c %s "channel/linux-64/$archive")" \
            '{key:$filename,value:(. + {sha256:$hash,size:$size})}' build/info/index.json >> records
        (cd "$package" && sha256sum "$payload") >> expected-files
        previous=$name
    done
    jq -s '{info:{subdir:"linux-64"},packages:from_entries,"packages.conda":{},repodata_version:1}' records \
        > channel/linux-64/repodata.json
    printf '%s\n' '{"info":{"subdir":"noarch"},"packages":{},"packages.conda":{},"repodata_version":1}' > channel/noarch/repodata.json
    if [[ $graph == dag ]]; then previous=chain-0001; fi
    printf '[dependencies]\n%s = "1.0.0"\n' "$previous" > forge/envforge.toml
    cat > pixi/pixi.toml <<MANIFEST
[workspace]
name = "envforge-scale-$size"
channels = ["file://$case_dir/channel"]
platforms = ["linux-64"]

[dependencies]
$previous = "==1.0.0"
MANIFEST
    # Keep the pristine unpacked source separate from the registry built by
    # the compressed adapter. Both representations come from identical bytes.
    mv native forge/registry
    forge_status=measured
    if ! (cd forge && "$FORGE_BIN" lock) > forge-probe.log 2>&1; then
        grep -q 'resolver limit exceeded' forge-probe.log
        forge_status='N/A: resolver limit exceeded'
    fi
    "$invoke" "$case_dir" pixi resolve
    (cd pixi && RATTLER_CACHE_DIR="$case_dir/primed-cache" "$PIXI_BIN" install --locked --no-hard-links --no-ref-links --no-symbolic-links)
    if [[ $forge_status == measured ]]; then "$invoke" "$case_dir" forge unpacked; fi
    verify() {
        local tool=$1 prefix
        if [[ $tool == forge ]]; then
            prefix=$(find forge/.envforge -mindepth 1 -maxdepth 1 -type d -name 'env-*')
            awk '/^package / {print $2, $3}' forge/envforge.lock | sort | cmp expected -
        else
            prefix=pixi/.pixi/envs/default
            jq -r '[.name,.version] | join(" ")' "$prefix"/conda-meta/*.json | sort | cmp expected -
        fi
        (cd "$prefix" && sha256sum --quiet -c "$case_dir/expected-files")
        test "$(find "$prefix/share/scale" -type f | wc -l)" -eq "$size"
    }
    verify pixi
    if [[ $forge_status == measured ]]; then verify forge; fi
    tasks=()
    for workload in resolve unpacked compressed; do
        if [[ $workload == compressed ]]; then mv forge/registry native; fi
        if [[ $workload == unpacked ]]; then mv channel channel-away; fi
        for block in 1 2; do
            case "$workload" in
                resolve) prepare="rm -f '$case_dir/forge/envforge.lock' '$case_dir/pixi/pixi.lock'" ;;
                unpacked) prepare="rm -rf '$case_dir/forge/.envforge' '$case_dir/pixi/.pixi'" ;;
                compressed) prepare="rm -rf '$case_dir/forge/.envforge' '$case_dir/pixi/.pixi' '$case_dir/forge/registry' '$case_dir/cold-cache'" ;;
            esac
            a="$invoke $case_dir forge $workload"
            b="$invoke $case_dir pixi $workload"
            if [[ $forge_status != measured ]]; then commands=(-n Pixi "$b")
            elif [[ $block == 1 ]]; then commands=(-n EnvForge "$a" -n Pixi "$b")
            else commands=(-n Pixi "$b" -n EnvForge "$a"); fi
            "$hyperfine" --shell none --runs 5 --warmup 1 --prepare "$prepare" "${commands[@]}" \
                --export-json "$workload-$block.json"
            if [[ $workload == resolve ]]; then
                if [[ $forge_status == measured ]]; then (cd forge && "$FORGE_BIN" lock); fi
                "$invoke" "$case_dir" pixi resolve
            elif [[ $block == 1 || $forge_status != measured ]]; then verify pixi
            else verify forge; fi
        done
        if [[ $workload == unpacked ]]; then mv channel-away channel; fi
        jq -s --arg mode "$workload" '{workload:$mode,hyperfine:.}' "$workload-1.json" "$workload-2.json" > "$workload.json"
        tasks+=("$workload.json")
    done
    jq -s --argjson size "$size" --arg status "$forge_status" \
        '{packages:$size,envforge_status:$status,verified:true,workloads:.}' "${tasks[@]}" > results.json
    results+=("$case_dir/results.json")
done
jq -s --arg graph "$graph" --arg envforge "$("$FORGE_BIN" --version)" --arg pixi "$("$PIXI_BIN" --version)" \
    --arg hyperfine "$("$hyperfine" --version)" --arg host "$(uname -srmo)" \
    --arg measured_at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson logical_cpus "$(nproc)" \
    --arg envforge_sha "$(sha256sum "$FORGE_BIN" | cut -d' ' -f1)" --arg pixi_sha "$(sha256sum "$PIXI_BIN" | cut -d' ' -f1)" \
    --arg hyperfine_sha "$(sha256sum "$hyperfine" | cut -d' ' -f1)" \
    '{measured_at:$measured_at,host:$host,logical_cpus:$logical_cpus,graph:$graph,
      versions:{envforge:$envforge,pixi:$pixi,hyperfine:$hyperfine},
      binary_sha256:{envforge:$envforge_sha,pixi:$pixi_sha,hyperfine:$hyperfine_sha},
      trials_per_comparable_cell:10,blocks:2,warmups_per_block:1,cases:.}' "${results[@]}" > "$output"
