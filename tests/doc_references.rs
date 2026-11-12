//! 注释与文档里代码引用的存在性护栏。
//!
//! 这个仓库的决策记录全在代码注释与 `docs/` 里(见 `CLAUDE.md`「仓库现状与约定」),
//! 它们靠「由 `某文件.rs::某测试` 守」「见 `模块::函数`」这类引用互相指路。改名、拆分、
//! 挪文件时编译器不看这些文字,引用会悄悄变成死链,读者顺着找过去扑空。这里逐条核对
//! 反引号里的三种写法:
//! - `路径.rs::名字`(可再接 `::名字`):路径按后缀匹配仓库里的文件,首个名字必须是那里
//!   定义或导入的项,其后各段(方法、变体、字段)至少要在该文件里出现;
//! - `模块::名字`:首段是 `src/` 下的模块时,按模块路径找到最深的文件,规则同上;首段
//!   不是本仓库模块的(`gpui::test`、`Self::ALL`)不管;
//! - 五段以上的 snake_case 名(测试名的形状):本仓库或 vendor 里必须有同名 `fn`。
//!
//! 只扫 `.rs` 的注释和 `CLAUDE.md`、`docs/` 下的 Markdown。本 crate 是 binary 无 lib
//! target,这里只读文件、不 `use` 主 crate,所以能当集成测试跑。

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// 引用可能指向的代码。vendor 也算:补丁说明会引 vendor 里的回归测试。
const CODE_ROOTS: [&str; 5] = [
    "src",
    "tests",
    "examples",
    "vendor/gpui-component/crates",
    "vendor/gpui-windows/src",
];
/// 读其中注释的代码。vendor 的注释是上游写的,不归这里管。
const COMMENT_ROOTS: [&str; 3] = ["src", "tests", "examples"];
/// 读全文的 Markdown(目录递归)。
const DOC_ROOTS: [&str; 2] = ["CLAUDE.md", "docs"];
/// 当作测试名核对的最少段数。三四段的 snake_case 名多是 gpui 的方法或局部变量,
/// 它们不在本仓库里,核对不了。
const TEST_NAME_SEGMENTS: usize = 5;
/// 算作「定义」的前导关键字。
const ITEM_KEYWORDS: [&str; 10] = [
    "fn",
    "struct",
    "enum",
    "trait",
    "type",
    "const",
    "static",
    "mod",
    "union",
    "macro_rules!",
];

struct Source {
    /// 相对仓库根、以 `/` 分隔的路径。
    path: String,
    text: String,
}

/// `relative` 是文件就读它,是目录就递归读其中扩展名为 `extension` 的文件。
fn load(relative: &str, extension: &str) -> Vec<Source> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    let mut stack = vec![root.join(relative)];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path).expect("目录读不到") {
                stack.push(entry.expect("目录项读不到").path());
            }
        } else if path.extension().is_some_and(|e| e == extension) {
            found.push(read(&root, &path));
        }
    }
    found
}

fn read(root: &Path, path: &Path) -> Source {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("读不到 {}: {e}", path.display()))
        .replace("\r\n", "\n");
    let relative = path.strip_prefix(root).unwrap_or(path);
    Source {
        path: relative.to_string_lossy().replace('\\', "/"),
        text,
    }
}

/// `.rs` 一行里的注释文字。行尾注释要求 ` // ` 前的引号成对,免得把字符串里的 `//`
/// 当成注释。
fn comment(line: &str) -> Option<&str> {
    if let Some(rest) = line.trim_start().strip_prefix("//") {
        return Some(rest);
    }
    let index = line.find(" // ")?;
    line[..index]
        .matches('"')
        .count()
        .is_multiple_of(2)
        .then(|| &line[index + 4..])
}

/// 成对反引号里的内容;落单的反引号不算。
fn spans(text: &str) -> Vec<&str> {
    let pieces: Vec<&str> = text.split('`').collect();
    pieces
        .iter()
        .enumerate()
        .filter(|&(index, _)| index % 2 == 1 && index + 1 < pieces.len())
        .map(|(_, piece)| *piece)
        .collect()
}

/// 一处反引号内容:在哪(文件:行)与原文。
struct Mention {
    place: String,
    span: String,
}

fn mentions(code: &[Source], docs: &[Source]) -> Vec<Mention> {
    let mut found = Vec::new();
    let mut collect = |source: &Source, number: usize, text: &str| {
        found.extend(spans(text).into_iter().map(|span| Mention {
            place: format!("{}:{}", source.path, number + 1),
            span: span.to_owned(),
        }));
    };
    let commented = code.iter().filter(|source| {
        COMMENT_ROOTS
            .iter()
            .any(|root| source.path.starts_with(&format!("{root}/")))
    });
    for source in commented {
        for (number, line) in source.text.lines().enumerate() {
            if let Some(text) = comment(line) {
                collect(source, number, text);
            }
        }
    }
    for source in docs {
        // 围栏代码块里是命令行,不是行内引用。
        let mut fenced = false;
        for (number, line) in source.text.lines().enumerate() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
            } else if !fenced {
                collect(source, number, line);
            }
        }
    }
    found
}

#[derive(Debug, PartialEq)]
enum Reference<'a> {
    /// `路径.rs::名字(::名字)*`,`stem` 不含 `.rs`。
    File { stem: &'a str, names: Vec<&'a str> },
    /// `模块::名字(::名字)*`,首段小写。
    Module(Vec<&'a str>),
    /// 五段以上的 snake_case 名。
    TestName(&'a str),
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_ident(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && word.chars().all(is_ident_char)
}

fn classify(span: &str) -> Option<Reference<'_>> {
    // 调用写法只看名字:`release_sidebar(宽度, 页)` 里的参数不是引用的一部分。
    let span = span.split('(').next().unwrap_or(span).trim();
    let span = span.strip_prefix("crate::").unwrap_or(span);
    if let Some((stem, names)) = span.split_once(".rs::") {
        let names: Vec<&str> = names.split("::").collect();
        let path_like = !stem.is_empty()
            && stem
                .chars()
                .all(|c| is_ident_char(c) || matches!(c, '/' | '.' | '-'));
        return (path_like && names.iter().all(|name| is_ident(name)))
            .then_some(Reference::File { stem, names });
    }
    let segments: Vec<&str> = span.split("::").collect();
    if segments.len() > 1 {
        let module = segments[0].starts_with(|c: char| c.is_ascii_lowercase());
        return (module && segments.iter().all(|segment| is_ident(segment)))
            .then_some(Reference::Module(segments));
    }
    let snake = span.starts_with(|c: char| c.is_ascii_lowercase())
        && span
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && span.split('_').all(|part| !part.is_empty())
        && span.split('_').count() >= TEST_NAME_SEGMENTS;
    snake.then_some(Reference::TestName(span))
}

/// `name` 在 `text` 里作为完整单词出现的每个字节位置。
fn occurrences<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.match_indices(name)
        .map(|(index, _)| index)
        .filter(move |&index| {
            let before = text[..index].chars().next_back();
            let after = text[index + name.len()..].chars().next();
            !before.is_some_and(is_ident_char) && !after.is_some_and(is_ident_char)
        })
}

/// 紧挨在 `index` 前面的那个词(跳过空白);`macro_rules!` 连同感叹号算一个词。
fn word_before(text: &str, index: usize) -> &str {
    let head = text[..index].trim_end();
    let start = head
        .char_indices()
        .rev()
        .find(|&(_, c)| !(is_ident_char(c) || c == '!'))
        .map_or(0, |(at, c)| at + c.len_utf8());
    &head[start..]
}

/// 行首的 `名字,` `名字(` `名字 {` `名字 =`:枚举变体或登记表条目。
fn begins_entry(text: &str, index: usize, name: &str) -> bool {
    let line_start = text[..index].rfind('\n').map_or(0, |at| at + 1);
    let rest = text[index + name.len()..].trim_start_matches([' ', '\t']);
    text[line_start..index].trim().is_empty()
        && rest.chars().next().is_none_or(|c| ",({=\n".contains(c))
}

/// `name` 出现在某条 `use` 语句里(可能跨行)——再导出也算这个文件提供的项。
fn imports(text: &str, name: &str) -> bool {
    let mut statement = String::new();
    let mut inside = false;
    for line in text.lines() {
        if !inside {
            let Some((prefix, _)) = line.trim_start().split_once("use ") else {
                continue;
            };
            if !matches!(prefix.trim_end(), "" | "pub" | "pub(crate)" | "pub(super)") {
                continue;
            }
            inside = true;
            statement.clear();
        }
        statement.push_str(line);
        statement.push('\n');
        if line.contains(';') {
            inside = false;
            if occurrences(&statement, name).next().is_some() {
                return true;
            }
        }
    }
    false
}

/// `name` 是 `text` 里定义或导入的项;注释里顺嘴提到不算。
fn defines(text: &str, name: &str) -> bool {
    imports(text, name)
        || occurrences(text, name).any(|index| {
            ITEM_KEYWORDS.contains(&word_before(text, index)) || begins_entry(text, index, name)
        })
}

/// 首个名字是文件里的项,其后各段在文件里出现过。
fn resolves(text: &str, names: &[&str]) -> bool {
    let (first, rest) = names.split_first().expect("引用至少有一个名字");
    defines(text, first)
        && rest
            .iter()
            .all(|name| occurrences(text, name).next().is_some())
}

/// 按模块路径从 `src/` 往下找文件:`a::b::c` 依次试 `src/a.rs`、`src/a/b.rs`……返回最深
/// 的那个文件与剩下的名字;首段就不是本仓库模块时返回 `None`。
fn module_file<'c, 's, 't>(
    code: &'c [Source],
    segments: &'s [&'t str],
) -> Option<(&'c Source, &'s [&'t str])> {
    let mut dir = String::from("src");
    let mut found = None;
    for (depth, segment) in segments.iter().enumerate() {
        let candidates = [
            format!("{dir}/{segment}.rs"),
            format!("{dir}/{segment}/mod.rs"),
        ];
        let Some(file) = code.iter().find(|source| candidates.contains(&source.path)) else {
            break;
        };
        found = Some((file, &segments[depth + 1..]));
        dir = format!("{dir}/{segment}");
    }
    found
}

/// 全部代码里 `fn` 后面的名字。
fn function_names(code: &[Source]) -> HashSet<&str> {
    code.iter()
        .flat_map(|source| {
            occurrences(&source.text, "fn").filter_map(|index| {
                let rest = source.text[index + 2..].trim_start();
                let end = rest.find(|c: char| !is_ident_char(c)).unwrap_or(rest.len());
                (end > 0).then(|| &rest[..end])
            })
        })
        .collect()
}

/// 核对一处引用;找不到时返回原因。
fn check(reference: &Reference, code: &[Source], functions: &HashSet<&str>) -> Option<String> {
    match reference {
        Reference::File { stem, names } => {
            let path = format!("{stem}.rs");
            let suffix = format!("/{path}");
            let mut files = code
                .iter()
                .filter(|source| source.path == path || source.path.ends_with(&suffix))
                .peekable();
            if files.peek().is_none() {
                return Some(format!("找不到文件 {path}"));
            }
            let found = files.any(|file| resolves(&file.text, names));
            (!found).then(|| format!("{path} 里找不到 {}", names.join("::")))
        }
        Reference::Module(segments) => {
            let (file, rest) = module_file(code, segments)?;
            (!rest.is_empty() && !resolves(&file.text, rest))
                .then(|| format!("{} 里找不到 {}", file.path, rest.join("::")))
        }
        Reference::TestName(name) => {
            (!functions.contains(name)).then(|| "没有同名的 fn".to_owned())
        }
    }
}

#[test]
fn code_references_in_comments_and_docs_still_resolve() {
    let code: Vec<Source> = CODE_ROOTS
        .iter()
        .flat_map(|root| load(root, "rs"))
        .collect();
    let docs: Vec<Source> = DOC_ROOTS.iter().flat_map(|root| load(root, "md")).collect();
    let functions = function_names(&code);
    let mut seen = [0usize; 3];
    let mut broken = Vec::new();
    for mention in mentions(&code, &docs) {
        let Some(reference) = classify(&mention.span) else {
            continue;
        };
        seen[match reference {
            Reference::File { .. } => 0,
            Reference::Module(_) => 1,
            Reference::TestName(_) => 2,
        }] += 1;
        if let Some(reason) = check(&reference, &code, &functions) {
            broken.push(format!("{} `{}`:{reason}", mention.place, mention.span));
        }
    }
    // 扫描本身坏掉(某种写法一处都没认出来)时也要红,不能靠「没有报错」放行。
    assert!(
        seen.iter().all(|&count| count > 0),
        "三种写法应各认出至少一处(文件::名字、模块::名字、测试名):{seen:?}"
    );
    assert!(
        broken.is_empty(),
        "注释或文档里的代码引用失效了——改名、拆分或挪文件后把引用一起改掉:\n{}",
        broken.join("\n")
    );
}

/// 三种写法都认得出;调用括号与 `crate::` 前缀不碍事,其余反引号内容不当引用。
#[test]
fn each_reference_shape_is_recognised() {
    assert_eq!(
        classify("app/tests/input_card.rs::the_input_card_stops_at_its_width_cap"),
        Some(Reference::File {
            stem: "app/tests/input_card",
            names: vec!["the_input_card_stops_at_its_width_cap"],
        })
    );
    assert_eq!(
        classify("crate::theme::ICON"),
        Some(Reference::Module(vec!["theme", "ICON"]))
    );
    assert_eq!(
        classify("drag_session::resize_handle(id, grip)"),
        Some(Reference::Module(vec!["drag_session", "resize_handle"]))
    );
    assert_eq!(
        classify("the_input_card_stays_the_height_the_user_asked_for"),
        Some(Reference::TestName(
            "the_input_card_stays_the_height_the_user_asked_for"
        ))
    );
    for plain in [
        "cargo test --lib",
        "panel_close_ms",
        "mode_slider_*",
        "RevealHost::open",
        "#E4E7EC",
        "layers.md",
    ] {
        assert_eq!(classify(plain), None, "{plain}");
    }
}

/// 定义、导入、枚举变体与登记表条目算数,注释里顺嘴提到不算。
#[test]
fn only_definitions_and_imports_count() {
    let text = "use super::{Alpha, beta_gamma};\n\
                pub(crate) fn delta_epsilon() {}\n\
                // 注释里提到 zeta_eta,不算定义\n\
                enum Kind {\n    One,\n    Two(u8),\n}\n\
                macro_rules! catalog {\n    () => {};\n}\n";
    for name in [
        "Alpha",
        "beta_gamma",
        "delta_epsilon",
        "Kind",
        "One",
        "Two",
        "catalog",
    ] {
        assert!(defines(text, name), "{name}");
    }
    assert!(!defines(text, "zeta_eta"));
    assert!(!defines(text, "Alph"), "只认完整单词");
}

/// 只读注释里成对反引号的内容:字符串里的 `//`、落单的反引号都不算。
#[test]
fn only_paired_backticks_in_comments_are_read() {
    assert_eq!(comment("    /// 见 `a.rs::b`"), Some("/ 见 `a.rs::b`"));
    assert_eq!(comment("let url = \"http://x\"; // 见 `c`"), Some("见 `c`"));
    assert_eq!(comment("let s = \"a // b\";"), None);
    assert_eq!(spans("一 `甲` 二 `乙` 三 `丙"), vec!["甲", "乙"]);
}

/// 模块路径落到最深的那个文件;项挪进子模块后旧路径要报;外部 crate 不核对。
#[test]
fn module_paths_resolve_to_the_deepest_file() {
    let code = [
        Source {
            path: "src/panel.rs".into(),
            text: "mod entry;\nfn open() {}\n".into(),
        },
        Source {
            path: "src/panel/entry.rs".into(),
            text: "pub(super) enum Entry {\n    New,\n}\n".into(),
        },
    ];
    let functions = function_names(&code);
    let check_span = |span| check(&classify(span).unwrap(), &code, &functions);
    assert_eq!(check_span("panel::open"), None);
    assert_eq!(check_span("panel::entry::Entry::New"), None);
    assert_eq!(check_span("gpui::test"), None);
    assert!(check_span("panel::Entry").is_some());
    assert!(check_span("panel/entry.rs::Missing").is_some());
    assert!(check_span("missing.rs::open").is_some());
    assert!(check_span("an_old_test_name_was_renamed").is_some());
}
