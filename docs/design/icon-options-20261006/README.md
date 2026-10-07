# 右面板图标候选

用户要求重新寻找「文件」与「变更」图标，允许使用 Lucide 之外的图标库。以下均来自各项目官方仓库，原始图形保存在子目录；当前只是候选，没有替换应用里的图标。

`icon-candidates.png` 上方以 32px 放大形状，下方以 13px 显示原版缩放预览。颜色统一为应用的次级文字色；尚未经过 GPUI 原生窗口验证，不能据此断言最终像素效果。

| 编号 | 用途 | 图标 | 官方页面/来源 |
| --- | --- | --- | --- |
| F1 | 文件 | Tabler files | https://tabler.io/icons/icon/files |
| F2 | 文件 | Lucide files | https://lucide.dev/icons/files |
| F3 | 文件 | Heroicons document-duplicate | https://github.com/tailwindlabs/heroicons/blob/master/optimized/24/outline/document-duplicate.svg |
| F4 | 文件 | Phosphor folder-simple | https://github.com/phosphor-icons/core/blob/main/assets/regular/folder-simple.svg |
| C1 | 变更 | Tabler arrows-diff | https://tabler.io/icons/icon/arrows-diff |
| C2 | 变更 | Lucide git-compare-arrows | https://lucide.dev/icons/git-compare-arrows |
| C3 | 变更 | Phosphor git-diff | https://github.com/phosphor-icons/core/blob/main/assets/regular/git-diff.svg |
| C4 | 变更 | Phosphor git-branch | https://github.com/phosphor-icons/core/blob/main/assets/regular/git-branch.svg |

优先建议 F1 + C1：形状较简洁，同一图标库，13px 下内部留白较充足。C1 的含义偏「差异/比较」，和「变更」文字一起使用；希望强调版本管理语义时可选 C3。

其余已收集候选：Lucide folder-tree、Tabler git-compare、Phosphor files、Heroicons code-bracket-square。前两者有更多细节，Phosphor files 有内部文字线，Heroicons 的代码符号不如差异符号准确，因此未放入首轮对比图。

下载记录、原始 URL 和许可证见 [Lucide / Tabler](lucide-tabler/README.md) 与 [Phosphor / Heroicons](other-libraries/SOURCES.md)。Lucide 为 ISC，其余三库为 MIT；所需许可原文已保存在各子目录。
