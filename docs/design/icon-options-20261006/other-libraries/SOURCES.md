# Alternative icon candidates

Retrieved on 2026-10-06 from the icon libraries' official GitHub repositories. Every listed download returned HTTP 200 and parsed as XML with an `svg` document element. SVG files are unmodified response content encoded as UTF-8; original geometry, viewBox, and fill/stroke attributes are preserved.

| Local SVG | Intended use | Official source | Design note |
| --- | --- | --- | --- |
| `phosphor-files.svg` | Files | [Phosphor / files, regular](https://raw.githubusercontent.com/phosphor-icons/core/main/assets/regular/files.svg) | Two folded document sheets with two content rules; recognizable file collection, but more detail at 13px. |
| `phosphor-folder-simple.svg` | Files | [Phosphor / folder-simple, regular](https://raw.githubusercontent.com/phosphor-icons/core/main/assets/regular/folder-simple.svg) | Closed folder with minimal silhouette; visually simpler than the rejected open-folder icon. |
| `phosphor-git-diff.svg` | Changes | [Phosphor / git-diff, regular](https://raw.githubusercontent.com/phosphor-icons/core/main/assets/regular/git-diff.svg) | Two nodes and opposing angled arrows; clear comparison/change symbol without plus/minus characters in a page. |
| `phosphor-git-branch.svg` | Changes | [Phosphor / git-branch, regular](https://raw.githubusercontent.com/phosphor-icons/core/main/assets/regular/git-branch.svg) | Three nodes joined as a branch; open silhouette, although its meaning is source control/branching rather than a diff specifically. |
| `heroicons-document-duplicate.svg` | Files | [Heroicons / document-duplicate, 24px outline](https://raw.githubusercontent.com/tailwindlabs/heroicons/master/optimized/24/outline/document-duplicate.svg) | Two overlapping sheets without internal content rules; cleaner file-collection candidate than Phosphor files. |
| `heroicons-code-bracket-square.svg` | Changes | [Heroicons / code-bracket-square, 24px outline](https://raw.githubusercontent.com/tailwindlabs/heroicons/master/optimized/24/outline/code-bracket-square.svg) | Code brackets inside a square; a panel-like code symbol, but less precise for changed code. |

## Recommended pairs

1. **Phosphor `git-diff` + Heroicons `document-duplicate`**: most precise changes icon plus the cleanest stacked-document option. Both have nominal line thickness of 0.8125px when uniformly scaled to a 13px square: Phosphor regular's 16/256 thickness and Heroicons' 1.5/24 stroke. Optical size should still be checked in the app.
2. **Phosphor `git-diff` + Phosphor `folder-simple`**: consistent library styling and the fewest small details, suited to a compact 13px sidebar.
3. **Phosphor `git-branch` + Phosphor `files`**: conventional source-control and file-stack shapes; requires checking whether the extra document rules survive at the app's display scale.

These are geometry-based recommendations, not a claim of rendered or in-app visual verification. No production source or asset has been changed.

## Licenses

- **Phosphor Icons: MIT**, copyright (c) 2023 Phosphor Icons. [Official license](https://raw.githubusercontent.com/phosphor-icons/core/main/LICENSE), copied to `LICENSE-phosphor.txt` (HTTP 200).
- **Heroicons: MIT**, copyright (c) Tailwind Labs, Inc. [Official license](https://raw.githubusercontent.com/tailwindlabs/heroicons/master/LICENSE), copied to `LICENSE-heroicons.txt` (HTTP 200).

Retain the relevant copyright and permission notice if these icons are distributed with the application.
