# 领域文档

工程类 skill 探索本代码库时,该怎么消费领域文档。

## 动手探索前先读

- 根目录 **`CONTEXT.md`**
- **`docs/adr/`** —— 读与你即将动的区域相关的 ADR。

本仓库是**单上下文**布局(单 binary crate,刻意不做 workspace),
没有 `CONTEXT-MAP.md`,也没有 context 级的 `src/<context>/docs/adr/`。

这些文件**不存在时静默跳过**。不要提示它们缺失,也不要建议提前创建。
`/domain-modeling`(经 `/grill-with-docs` 与 `/improve-codebase-architecture` 抵达)
会在术语或决策真正定下来时惰性创建。

## 文件结构

```
/
├── CONTEXT.md
├── docs/adr/
│   ├── 0001-两层平面模型.md
│   └── 0002-vendor-fork-而非-cargo-缓存.md
└── src/
```

## 用词表里的词

输出里点到某个领域概念时(issue 标题、重构提案、假设、测试名),
用 `CONTEXT.md` 里定义的那个词,不要漂移到词表明确回避的同义词。

需要的概念还不在词表里,这本身是个信号——要么你在造项目不用的语言(重新考虑),
要么是真缺口(记下来给 `/domain-modeling`)。

## ADR 冲突要摆到台面上

输出与既有 ADR 矛盾时,显式说出来,不要悄悄覆盖:

> _与 ADR-0002(vendor fork 而非 cargo 缓存)冲突——但值得重开,因为……_

## 本仓库的特殊前情

CLAUDE.md 记着:仓库历史被刻意清空过,`git log` / `git blame` 查不出任何一行代码的来由,
**代码注释是唯一的决策记录**。所以读 ADR 之外,动 `reveal.rs` / `edge_gesture.rs` /
`row_icon.rs` / `theme.rs` / vendor 补丁这些地方**务必先读该处注释与测试**——
里面记的是被否掉的方案和踩过的坑。
