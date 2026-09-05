# Triage 标签

skill 内部用五个标准 triage 角色说话。本表把角色映射到本仓库 issue tracker 里
**真实存在**的标签字符串。

| skill 里的角色    | 本仓库的标签      | 含义                            |
| ----------------- | ----------------- | ------------------------------- |
| `needs-triage`    | `needs-triage`    | 维护者需要评估这个 issue        |
| `needs-info`      | `needs-info`      | 等报告者补充信息                |
| `ready-for-agent` | `ready-for-agent` | 已完全说清,AFK agent 可直接接手 |
| `ready-for-human` | `ready-for-human` | 需要人来实现                    |
| `wontfix`         | `wontfix`         | 不会处理                        |

skill 提到某个角色时(例如「apply the AFK-ready triage label」),用表中右列对应的
标签字符串。改词表就改右列。

## 与仓库原有标签的关系

仓库里 GitHub 默认那套(`bug` / `enhancement` / `documentation` / `duplicate` /
`good first issue` / `help wanted` / `invalid` / `question`)是**分类**标签,
本表五个是**状态**标签——两个正交维度,同时挂在一个 issue 上不冲突,不需要映射。

`wontfix` 与仓库原有那个重合,直接复用(描述 "This will not be worked on"),没有另建。

## 核验

**右列五个标签必须在 GitHub 上真实存在**,否则 `/triage` 会在
`gh issue edit --add-label` 上直接失败。核一遍:

```bash
gh label list --limit 50
```

本文件上一版写的是「其余四个由本次 setup 创建」——一句关于过去动作的断言。
它后来不成立了(四个标签并不存在),而文档本身不会报错,`/triage` 直到真跑起来
才会炸。所以这里记的是**当下该成立的事实**加一条能立刻核的命令,不是历史。
