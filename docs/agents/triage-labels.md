# Triage 标签

skill 内部用五个标准 triage 角色说话。本表把角色映射到本仓库 issue tracker 里**真实存在**的标签字符串。

| skill 里的角色    | 本仓库的标签      | 含义                            |
| ----------------- | ----------------- | ------------------------------- |
| `needs-triage`    | `needs-triage`    | 维护者需要评估这个 issue        |
| `needs-info`      | `needs-info`      | 等报告者补充信息                |
| `ready-for-agent` | `ready-for-agent` | 已完全说清,AFK agent 可直接接手 |
| `ready-for-human` | `ready-for-human` | 需要人来实现                    |
| `wontfix`         | `wontfix`         | 不会处理                        |

skill 提到某个角色时(例如「apply the AFK-ready triage label」),用表中右列对应的标签字符串。

改词表就改右列。

## 与仓库原有标签的关系

仓库里 GitHub 默认那套(`bug` / `enhancement` / `documentation` / `duplicate` /
`good first issue` / `help wanted` / `invalid` / `question`)是**分类**标签,
本表五个是**状态**标签——两个正交维度,同时挂在一个 issue 上不冲突,不需要映射。

`wontfix` 是唯一重合的:直接复用仓库原有的那个(描述 "This will not be worked on"),
没有另建。其余四个由本次 setup 创建。
