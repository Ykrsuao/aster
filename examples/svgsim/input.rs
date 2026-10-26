//! 文件读取只负责把资源名映射到同目录的 SVG;处理顺序与尺寸由 icon_asset 决定。
//! 派生层必须读取当前目录的完整原图,不能回退到应用打包的另一份资源。

use std::{fs, path::Path};

use anyhow::{ensure, Context as _, Result};

use crate::icon_asset::{self, PreparedIcon};

pub fn load(path: &Path, raw: bool) -> Result<PreparedIcon> {
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("图标路径缺少 UTF-8 文件名")?;
    let resource = format!("icons/{filename}");
    ensure!(
        icon_asset::is_icon(&resource),
        "{} 不是 SVG 图标",
        path.display()
    );
    if raw {
        return Ok(PreparedIcon {
            svg: fs::read_to_string(path).with_context(|| format!("读不到 {}", path.display()))?,
            spec: icon_asset::spec(&resource),
        });
    }
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    icon_asset::load(&resource, &|source| {
        let relative = source
            .strip_prefix("icons/")
            .context("图标依赖不在 icons/ 下")?;
        let source = directory.join(relative);
        fs::read(&source)
            .with_context(|| format!("读不到 {}", source.display()))
            .map(Some)
    })?
    .with_context(|| format!("缺少图标 {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let time = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "rivus svgsim 搜索-{}-{time}-{id}",
                std::process::id(),
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            for filename in ["search.svg", "search-handle.svg"] {
                let _ = fs::remove_file(self.0.join(filename));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn search_layers_use_the_selected_directory_and_report_missing_dependencies() {
        let fixture = Fixture::new();
        let handle = fixture.0.join("search-handle.svg");
        let original_handle = include_str!("../../assets/icons/search-handle.svg");
        fs::write(&handle, original_handle).unwrap();

        let missing = load(&handle, false).unwrap_err();
        let message = format!("{missing:#}");
        assert!(message.contains("search.svg"), "{message}");
        assert!(message.contains(fixture.0.to_str().unwrap()), "{message}");

        // RAW 只读请求的原文件,即使完整图不存在也能比较拆层前的几何。
        assert_eq!(load(&handle, true).unwrap().svg, original_handle);

        // 改动这份副本的外端,确认处理的是同目录原图,而非偷偷读取仓库或 Embedded。
        let search = include_str!("../../assets/icons/search.svg").replace("m21 21", "m20 21");
        fs::write(fixture.0.join("search.svg"), search).unwrap();
        let prepared = load(&handle, false).unwrap();
        assert!(prepared.svg.contains("M20 21"), "{}", prepared.svg);
        assert!(!prepared.svg.contains("<circle "));
    }

    #[test]
    fn a_missing_requested_file_reports_its_path() {
        let fixture = Fixture::new();
        let missing = fixture.0.join("search-handle.svg");
        for raw in [false, true] {
            let error = load(&missing, raw).unwrap_err();
            assert!(format!("{error:#}").contains(missing.to_str().unwrap()));
        }
    }
}
