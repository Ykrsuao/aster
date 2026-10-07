# 文件与变更图标候选（Lucide / Tabler）

检索日期：2026-10-06。共 6 枚，全部来自项目官方 GitHub 仓库。原始 SVG 以 HTTP 响应文件保存，未修改坐标、描边、注释或格式。所有下载均为 HTTP 200，并通过 XML SVG 根节点验证；SHA-256 与来源见 sources.json。GitHub contents API 当时返回未登录速率限制，随后使用公开 raw GitHub 地址成功获取，未将 API 失败当作候选缺失。

这里只收集候选，没有修改生产 src/assets，没有构建或重启应用。

## 建议

文件首选 **Tabler files**，备选 **Lucide files**。两者使用文档叠放，区别于此前使用过的打开或双文件夹。Tabler 版更紧凑清楚；Lucide 版更舒展、沿用现有图标库。

变更首选 **Tabler arrows-diff**：只保留两条反向箭头，白色条目上更轻、更容易看清。若更重视版本比较语义，可选 Lucide git-compare-arrows，代价是 13px 时较密。两个 git-compare 候选结构相近，最终给用户预览时可只保留其中一枚。

## 候选

### Lucide / files

- 官方页面：https://lucide.dev/icons/files
- 原始 SVG：https://raw.githubusercontent.com/lucide-icons/lucide/main/icons/files.svg
- 本地原件：lucide-files.svg
- 许可证：ISC
- 语义：文件集合：两张叠放文档。
- 13px 优点：轮廓开阔、轴向直线清晰，比文件夹语义更贴近文件。
- 13px 局限：前后两页有复制/副本含义；折角在 13px 显得偏密。
- 现有 svgsim.exe 模拟：墨迹 64 像素、灰边 24 像素。

### Lucide / folder-tree

- 官方页面：https://lucide.dev/icons/folder-tree
- 原始 SVG：https://raw.githubusercontent.com/lucide-icons/lucide/main/icons/folder-tree.svg
- 本地原件：lucide-folder-tree.svg
- 许可证：ISC
- 语义：文件目录树：左侧树干与两层目录。
- 13px 优点：与文件浏览器层级内容对应，区别于此前的文件夹造型。
- 13px 局限：13px 内有两枚小目录、树干和分支，细节最多、视觉最密。
- 现有 svgsim.exe 模拟：墨迹 86 像素、灰边 38 像素。

### Lucide / git-compare-arrows

- 官方页面：https://lucide.dev/icons/git-compare-arrows
- 原始 SVG：https://raw.githubusercontent.com/lucide-icons/lucide/main/icons/git-compare-arrows.svg
- 本地原件：lucide-git-compare-arrows.svg
- 许可证：ISC
- 语义：版本差异比较：两个节点与反向箭头。
- 13px 优点：代码变更语义明显，大圆端点比 Tabler 版更易辨认。
- 13px 局限：细节较多、圆和斜线抗锯齿明显，13px 时显得繁忙。
- 现有 svgsim.exe 模拟：墨迹 80 像素、灰边 57 像素。

### Tabler / files

- 官方页面：https://tabler.io/icons/icon/files
- 原始 SVG：https://raw.githubusercontent.com/tabler/tabler-icons/main/icons/outline/files.svg
- 本地原件：tabler-files.svg
- 许可证：MIT
- 语义：文件集合：两张叠放文档。
- 13px 优点：轮廓比 Lucide 版紧凑，13px 模拟中墨迹57像素、灰边占32%，本组最清晰。
- 13px 局限：轮廓更窄；与复制命令图标可能混淆。
- 现有 svgsim.exe 模拟：墨迹 57 像素、灰边 18 像素。

### Tabler / git-compare

- 官方页面：https://tabler.io/icons/icon/git-compare
- 原始 SVG：https://raw.githubusercontent.com/tabler/tabler-icons/main/icons/outline/git-compare.svg
- 本地原件：tabler-git-compare.svg
- 许可证：MIT
- 语义：版本差异比较：两个节点与反向箭头。
- 13px 优点：与 Lucide 类似但更紧凑，墨迹面积较少。
- 13px 局限：两个半径2的节点在13px约直径2.17px，圆心容易糊；优先级低于 arrows-diff。
- 现有 svgsim.exe 模拟：墨迹 67 像素、灰边 46 像素。

### Tabler / arrows-diff

- 官方页面：https://tabler.io/icons/icon/arrows-diff
- 原始 SVG：https://raw.githubusercontent.com/tabler/tabler-icons/main/icons/outline/arrows-diff.svg
- 本地原件：tabler-arrows-diff.svg
- 许可证：MIT
- 语义：差异比较：上下两条反向箭头。
- 13px 优点：只有两根箭头，留白最大、13px仍能辨认方向；没有加减号或文件外框。
- 13px 局限：也可能被理解成交换/传输，需要“变更”文字锚定语义。
- 现有 svgsim.exe 模拟：墨迹 40 像素、灰边 26 像素。

## 小尺寸验证范围

使用仓库现有已编译的 target/debug/examples/svgsim.exe，以 13px 图标盒、1px 绝对描边运行了全部 SVG，全部解析和吸附成功。输出保存在 svgsim-13px.txt。没有运行 cargo；模拟器二进制版本没有重新验证，因此数据用于本轮形状比较，不代替应用真机验收。灰边比例受曲线和斜线数量影响，不可将它单独当成美观分数。

## 许可证

- Lucide 官方许可证：https://raw.githubusercontent.com/lucide-icons/lucide/main/LICENSE 。已原样保存 LUCIDE-LICENSE.txt。这三枚不在 Feather 衍生图标清单，适用 ISC；保留完整版权和许可文本。
- Tabler 官方许可证：https://raw.githubusercontent.com/tabler/tabler-icons/main/LICENSE 。已原样保存 TABLER-LICENSE.txt，适用 MIT。

