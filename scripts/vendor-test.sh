#!/usr/bin/env bash
# 跑 vendor/gpui-component 里某个 crate 自己的单测(默认 gpui-base)。
#
# vendor 是独立工作区。每次用独立副本解析测试依赖，避免覆盖用户的清单和锁文件。
# 借根 Cargo.lock 起步并共用 target，首次会联网补齐额外的 dev-dependencies。
#
# 用法:scripts/vendor-test.sh [cargo test 参数…]     例:scripts/vendor-test.sh tooltip
#      VENDOR_CRATE=crates/component VENDOR_PACKAGE=gpui-component scripts/vendor-test.sh …  跑别的 crate
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
vendor="$root/vendor/gpui-component"
member=${VENDOR_CRATE:-crates/base}
package=${VENDOR_PACKAGE:-gpui-base}

mkdir -p "$root/.local"
work=$(mktemp -d "$root/.local/vendor-test.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
cp -R "$vendor"/{crates,examples,themes,README.md,LICENSE-APACHE} "$work/"
cp "$root/Cargo.lock" "$work/Cargo.lock"

awk -v member="$member" '
    /^default-members/ { next }
    /^members = \[/ { printf "members = [\"%s\"]\n", member; skip = 1; next }
    skip && /^\]/ { skip = 0; next }
    skip { next }
    # 略过上游构建优化，复用根包的 dev 配置。
    /^\[/ { drop = 0 }
    /^\[profile\./ { drop = 1 }
    drop { next }
    # gpui_platform 的 feature 集与根 Cargo.toml 对齐,才能复用根 target 里已编译的 gpui
    /^gpui_platform = / { sub(/features = \[[^]]*\]/, "features = [\"font-kit\"]") }
    { print }
' "$vendor/Cargo.toml" > "$work/Cargo.toml"

# 上游 2026-10 起部分单测依赖 `test-support` 特性下的 test_support 模块(base 与 component 都有)。
CARGO_TARGET_DIR="$root/target" cargo test \
    --manifest-path "$work/Cargo.toml" -p "$package" --features test-support "$@"
