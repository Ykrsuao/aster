#!/usr/bin/env bash
# 跑 vendor/gpui-component 里某个 crate 自己的单测(默认 gpui-base)。
#
# 根 `cargo test` 只跑本 crate:vendor 是 path 依赖、不是工作区成员(本仓库刻意不做
# workspace),`cargo test -p gpui-base` 会被 cargo 拒绝(它要 dev-dependencies)。直接
# `--manifest-path vendor/gpui-component/Cargo.toml` 也不行:快照只含根 Cargo.toml 与我们真正
# 构建的四个 crate,上游工作区成员表里的 story/kit/shell/examples 根本不存在,cargo 连清单都
# 加载不了。
#
# 这里临时把成员表裁到目标 crate、借根 Cargo.lock 起步解析、共用根 target 目录(gpui 不必
# 重编,首次约两分钟,之后增量),跑完原样恢复——`git status` 不该留下任何东西。dev-dependencies
# 里有根 lock 没有的 crate(criterion、gpui-pre-reqwest-client…),首次会联网补齐那几项。
#
# 用法:scripts/vendor-test.sh [cargo test 参数…]     例:scripts/vendor-test.sh tooltip
#      VENDOR_CRATE=crates/component VENDOR_PACKAGE=gpui-component scripts/vendor-test.sh …  跑别的 crate
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
vendor="$root/vendor/gpui-component"
member=${VENDOR_CRATE:-crates/base}
package=${VENDOR_PACKAGE:-gpui-base}

backup=$(mktemp)
cp "$vendor/Cargo.toml" "$backup"
restore() {
    cp "$backup" "$vendor/Cargo.toml"
    rm -f "$vendor/Cargo.lock" "$backup"
}
trap restore EXIT

awk -v member="$member" '
    /^default-members/ { next }
    /^members = \[/ { printf "members = [\"%s\"]\n", member; skip = 1; next }
    skip && /^\]/ { skip = 0; next }
    skip { next }
    # profile / metadata / patch 段对单测无用;[patch.crates-io] 指向的 git 仓库本机未必有。
    # 先在任何段头上复位,再决定要不要丢——不靠这些段恰好排在文件末尾。
    /^\[/ { drop = 0 }
    /^\[profile\./ || /^\[workspace\.metadata/ || /^\[patch\./ { drop = 1 }
    drop { next }
    # gpui_platform 的 feature 集与根 Cargo.toml 对齐,才能复用根 target 里已编译的 gpui
    /^gpui_platform = / { sub(/features = \[[^]]*\]/, "features = [\"font-kit\"]") }
    { print }
' "$backup" > "$vendor/Cargo.toml"
cp "$root/Cargo.lock" "$vendor/Cargo.lock"

# 上游 2026-10 起部分单测依赖 `test-support` 特性下的 test_support 模块(base 与 component 都有)。
CARGO_TARGET_DIR="$root/target" cargo test \
    --manifest-path "$vendor/Cargo.toml" -p "$package" --features test-support "$@"
