# Issue tracker: GitHub

本仓库的 issue 与 PRD 都存为 GitHub issue(`Ykrsuao/Rivus`)。一切操作走 `gh` CLI——
它在 clone 目录里会自己从 `git remote -v` 推断仓库,不用显式传 `--repo`。

## 约定

- **建 issue**:`gh issue create --title "..." --body "..."`。多行正文用 heredoc。
- **读 issue**:`gh issue view <number> --comments`,评论用 `jq` 过滤,同时取回 labels。
- **列 issue**:`gh issue list --state open --json number,title,body,labels,comments --jq '[.[] | {number, title, body, labels: [.labels[].name], comments: [.comments[].body]}]'`,按需加 `--label` / `--state`。
- **评论**:`gh issue comment <number> --body "..."`
- **加/去标签**:`gh issue edit <number> --add-label "..."` / `--remove-label "..."`
- **关闭**:`gh issue close <number> --comment "..."`

标题与正文用**中文**,与本仓库其余文档一致(见 CLAUDE.md「仓库现状与约定」)。
标签字符串保持英文,那是要精确匹配的字面量。

## PR 是否作为 triage 入口

**PRs as a request surface: no.**
_(改成 `yes` 则本仓库把外部 PR 也当功能请求,`/triage` 读这个开关。)_

置为 `yes` 时,PR 走与 issue 相同的标签与状态机,用 `gh pr` 对应命令:

- **读 PR**:`gh pr view <number> --comments`,diff 用 `gh pr diff <number>`。
- **列出待 triage 的外部 PR**:`gh pr list --state open --json number,title,body,labels,author,authorAssociation,comments`,
  只保留 `authorAssociation` 为 `CONTRIBUTOR` / `FIRST_TIME_CONTRIBUTOR` / `NONE` 的(丢掉 `OWNER` / `MEMBER` / `COLLABORATOR`)。
- **评论 / 标签 / 关闭**:`gh pr comment`、`gh pr edit --add-label`/`--remove-label`、`gh pr close`。

GitHub 的 issue 与 PR **共用同一个编号空间**,光看 `#42` 分不出是哪种——
先 `gh pr view 42`,失败再回退 `gh issue view 42`。

## 当某个 skill 说「publish to the issue tracker」

建一个 GitHub issue。

## 当某个 skill 说「fetch the relevant ticket」

跑 `gh issue view <number> --comments`。
