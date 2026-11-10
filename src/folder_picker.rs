//! 目录选择器:一个跨平台入口 + 两个平台 adapter。
//!
//! **缝在这里,不在调用方。** 曾经 `Project::pick` 里直接摊着两条 `#[cfg]` 分支,
//! 于是:两个实现从不在同一次编译里出现(没有任何东西逼它们一致,一致纯属巧合);
//! 切换点是目标三元组而不是值,所以测试选不了分支;Windows 那条多出「启动就失败」
//! 一条错误路径,逼调用方多写一整个 arm——而那个 arm 必须记得解锁重入标志,
//! 忘了托盘就永久点不动;两条路的对话框标题还不一样(选择工作文件夹 / 选择文件夹),
//! 谁都没发现。
//!
//! 现在两条 adapter 的差异全部在本模块内部归一:
//! - 结局统一成 [`PickOutcome`](单路径,不是 `Vec`);
//! - 启动失败也从通道回来,调用方只有一条错误路径;
//! - 标题与按钮文案由本模块钉死,两条路共用。
//!
//! **两条路里唯一会腐烂的逻辑([`outcome_from`] / [`first_path`] / [`prompt_options`])
//! 刻意不带 `cfg`**——它们在任意平台都编译、都被测试。真正带 `cfg` 的只剩下面
//! 两个 adapter 各自那几行平台调用。
//!
//! ## 为什么不让两条路都在 Windows 上编译(展开说,因为这句容易读过去)
//!
//! 编译器**只检查它真正要编译的那部分代码**。`#[cfg(not(target_os = "windows"))]`
//! 标着的那段,在 Windows 上等于被注释掉了:里面可以有拼写错误、可以调用一个
//! 根本不存在的函数、类型可以完全对不上,`cargo build` 一万次也不会有提示。
//! 它看着像能用,实际上从来没人验证过它能不能编译。
//!
//! 那为什么不干脆让两段都编译?因为 Windows 那段用的 Win32 COM 接口
//! (`IFileOpenDialog` / `CoCreateInstance` 这些)在 Mac 与 Linux 上**根本不存在**,
//! 「两段同时编译」在物理上做不到。
//!
//! 于是折中:那段代码本来混着两种东西——**真碰平台的**(就 3 行:`prompt_for_paths`
//! 那一调用加 `Box::pin` 包装)与**跟平台毫无关系、只是碰巧被关在里面的**
//! (选择框怎么配、多路径取哪个、结果怎么解读)。后者是纯逻辑,两个平台一模一样,
//! 已经搬出 `cfg` —— 它们现在在 Windows 上照样编译、照样跑测试。
//!
//! 所以风险从「那条分支整体没人验证、可能全坏」缩到「未经验证的只剩 3 行」。
//! 真会怎么坏:哪天 gpui 把 `prompt_for_paths` 改名或改签名,在 Windows 上不会有
//! 任何提示,直到有人真在 Mac/Linux 上编译。
//!
//! 为什么不硬做那 3 行:一是给它加 `#[allow(dead_code)]`——但本 crate 的纪律是
//! 「没人引用就该删,靠编译器提醒」(见 `theme.rs` 头注释),为 3 行开这个口子不值;
//! 二是写成假装有人用了的绕形式,代价是下一个人读不懂为什么这么写。
//! **能捞的都捞了,剩下 3 行是捞不动的,选择写清楚而不是假装修完。**

use std::path::PathBuf;

use futures::channel::oneshot::Canceled;
use futures::future::LocalBoxFuture;
use gpui::{App, Window};
// 与 `prompt_options` 同一个 cfg:非测试的 Windows 构建里那个函数不存在,
// 这个类型也就没人用(本 crate 不用 allow(unused))。
#[cfg(any(not(target_os = "windows"), test))]
use gpui::PathPromptOptions;

/// 对话框标题。**只有原生 adapter 用得上**——gpui 的 `PathPromptOptions` 表达不了
/// 标题。取值仍收在本模块而不是搬进 `native`,免得将来 fallback 能设标题时各写一份。
///
/// 带 `cfg` 是因为非 Windows 上没有任何读者:不带的话它在那些平台是 `dead_code`,
/// 而本 crate 的验收线是零警告、且不用 `allow`(见 `theme.rs` 头注释),CI 的
/// Linux job 会直接红。方向与 [`prompt_options`] 那条 `cfg` 正好互补。
#[cfg(target_os = "windows")]
const DIALOG_TITLE: &str = "选择工作文件夹";
/// 确认按钮文案。原生 adapter 设成 OK 按钮标签,fallback 设成 `prompt`。
const CONFIRM_LABEL: &str = "选择文件夹";

/// 一次目录选择的结局。
///
/// 单路径:多选在缝这一侧就已经归一(见 [`first_path`]),调用方永远只看到
/// 「选了一个」「取消了」「坏了」三种,不必再判空 `Vec`。
#[derive(Debug, PartialEq, Eq)]
pub enum PickOutcome {
    Chosen(PathBuf),
    Cancelled,
    /// 选择器自身出错;**启动失败也走这里**。文案只进 stderr,不上界面。
    Failed(String),
}

/// 工作目录和项目新建共用选择器契约；闭包可捕获测试请求队列，不需要全局替身。
pub(crate) type FolderPicker =
    Box<dyn Fn(&Window, Option<PathBuf>, &App) -> LocalBoxFuture<'static, PickOutcome>>;

/// 弹系统目录选择框。
///
/// 接口(调用方需要知道的全部):单选、只选目录;不阻塞前台执行器;
/// 一定会从返回的 future 回来**恰好一个** [`PickOutcome`](含启动失败);
/// 标题与按钮文案由本模块决定,调用方不传。
///
/// 返回类型与 `project.rs` 那条缝写法一致(`LocalBoxFuture`),以前这边拼的是
/// `Pin<Box<dyn Future<…>>>`——同一个类型两种拼法,读者要自己确认它们相等。
pub fn pick_folder(
    window: &Window,
    initial_folder: Option<PathBuf>,
    cx: &App,
) -> LocalBoxFuture<'static, PickOutcome> {
    #[cfg(target_os = "windows")]
    {
        let _ = cx;
        native::pick(window, initial_folder)
    }
    #[cfg(not(target_os = "windows"))]
    {
        // gpui 的选择框表达不了起始目录,initial_folder 在这条路上只能丢掉
        let _ = (window, initial_folder);
        let delivered = cx.prompt_for_paths(prompt_options());
        Box::pin(async move { outcome_from(delivered.await.map(|result| result.map(first_path))) })
    }
}

/// 把「通道送回来的东西」归一成结局。
///
/// **两条 adapter 共用,刻意不带 `cfg`**:这是整条路上唯一会腐烂的判定,收在一处
/// 就能在任意平台被类型检查与测试。`Err(Canceled)` 是发送端在给出结果前就被丢掉
/// (线程 panic、任务被取消),按失败算——它不是「用户取消」,别混。
fn outcome_from(delivered: Result<anyhow::Result<Option<PathBuf>>, Canceled>) -> PickOutcome {
    match delivered {
        Ok(Ok(Some(path))) => PickOutcome::Chosen(path),
        Ok(Ok(None)) => PickOutcome::Cancelled,
        Ok(Err(error)) => PickOutcome::Failed(format!("{error:#}")),
        Err(Canceled) => PickOutcome::Failed("选择器在给出结果前中断".into()),
    }
}

/// 多路径取第一个,空表视同取消。
///
/// 即便 `multiple: false`,`prompt_for_paths` 的返回类型仍是 `Vec`;「取第一个」
/// 这条决定属于缝这一侧,不该让调用方每次自己判。原生 adapter 直接给单路径,
/// 用不到它,所以 cfg 与 [`prompt_options`] 同款——测试里仍然覆盖。
#[cfg(any(not(target_os = "windows"), test))]
fn first_path(paths: Option<Vec<PathBuf>>) -> Option<PathBuf> {
    paths.and_then(|paths| paths.into_iter().next())
}

/// fallback adapter 的选择框配置:只要目录、不要文件、单选。
///
/// `cfg` 带上 `test` 是为了让这段配置在 Windows 上也编译、也被测试——它是那条
/// 分支里最容易在无人编译的情况下写错的东西。非测试的 Windows 构建里它用不上,
/// 留着会触发 dead_code(本 crate 不用 `allow(dead_code)`)。
#[cfg(any(not(target_os = "windows"), test))]
fn prompt_options() -> PathPromptOptions {
    PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(CONFIRM_LABEL.into()),
    }
}

#[cfg(target_os = "windows")]
mod native {
    use std::path::PathBuf;
    use std::{ffi::c_void, thread};

    use anyhow::{Context as _, Result};
    use futures::channel::oneshot;
    use futures::future::LocalBoxFuture;
    use gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::{
        core::{HRESULT, HSTRING, PWSTR},
        Win32::{
            Foundation::HWND,
            System::Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
            },
            UI::Shell::{
                FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
                FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
            },
        },
    };

    use super::{outcome_from, PickOutcome, CONFIRM_LABEL, DIALOG_TITLE};

    /// `HRESULT_FROM_WIN32(ERROR_CANCELLED)`:用户按了取消。
    /// 这个字面量与 `ERROR_CANCELLED` 的关系由 `tests` 里那条钉住——写错了的话
    /// 「用户取消」会被当成错误记进 stderr,文件夹静默不变。
    const HRESULT_CANCELLED: HRESULT = HRESULT(0x8007_04C7_u32 as i32);

    pub fn pick(
        window: &Window,
        initial_folder: Option<PathBuf>,
    ) -> LocalBoxFuture<'static, PickOutcome> {
        let owner = owner_hwnd(window);
        let initial_folder = initial_folder.or_else(|| std::env::current_dir().ok());
        let (tx, rx) = oneshot::channel();

        // IFileOpenDialog::Show 是同步的。放进自己的 STA,Windows Shell 的初始化就
        // 不会卡住 GPUI 的前台执行器(原生对话框打开时 Shell 仍可能自己短暂显示等待光标)。
        let spawned = thread::Builder::new()
            .name("aster-folder-picker".into())
            .spawn(move || {
                let _ = tx.send(show_folder_picker(owner, initial_folder));
            });

        // 启动失败也从通道这一侧回去:调用方因此不需要第二条错误路径。
        // 以前那条路只在 Windows 存在,而且必须记得解锁重入标志,忘了托盘永久点不动。
        if let Err(error) = spawned {
            let message = format!("启动目录选择器线程失败: {error}");
            return Box::pin(async move { PickOutcome::Failed(message) });
        }
        Box::pin(async move { outcome_from(rx.await) })
    }

    fn owner_hwnd(window: &Window) -> Option<isize> {
        let handle = HasWindowHandle::window_handle(window).ok()?.as_raw();
        match handle {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
            _ => None,
        }
    }

    fn show_folder_picker(
        owner: Option<isize>,
        initial_folder: Option<PathBuf>,
    ) -> Result<Option<PathBuf>> {
        let _apartment = ComApartment::initialize()?;
        let dialog: IFileOpenDialog =
            unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }
                .context("creating the Windows folder picker")?;

        unsafe {
            dialog
                .SetOptions(FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_PICKFOLDERS)
                .context("configuring the Windows folder picker")?;
            dialog
                .SetTitle(&HSTRING::from(DIALOG_TITLE))
                .context("setting the folder picker title")?;
            dialog
                .SetOkButtonLabel(&HSTRING::from(CONFIRM_LABEL))
                .context("setting the folder picker button label")?;
        }

        if let Some(folder) = initial_folder.as_deref().filter(|path| path.is_dir()) {
            // 给一个具体的本地起始目录,免得 Shell 去恢复并枚举可能很慢的
            // 快速访问 / OneDrive / 网络位置。
            set_initial_folder(&dialog, folder).ok();
        }

        let owner = owner.map(|raw| HWND(raw as *mut c_void));
        if let Err(error) = unsafe { dialog.Show(owner) } {
            if error.code() == HRESULT_CANCELLED {
                return Ok(None);
            }
            return Err(error).context("showing the Windows folder picker");
        }

        let item = unsafe { dialog.GetResult() }.context("reading the selected folder")?;
        let display_name = OwnedCoTaskMemPwstr(
            unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }
                .context("reading the selected folder path")?,
        );
        let path =
            unsafe { display_name.0.to_string() }.context("decoding the selected folder path")?;
        Ok(Some(PathBuf::from(path)))
    }

    fn set_initial_folder(dialog: &IFileOpenDialog, folder: &std::path::Path) -> Result<()> {
        let folder = folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
        let item: IShellItem = unsafe {
            SHCreateItemFromParsingName(&HSTRING::from(folder.display().to_string()), None)
        }
        .context("creating the initial folder shell item")?;
        unsafe { dialog.SetFolder(&item) }.context("setting the initial folder")
    }

    struct ComApartment;

    impl ComApartment {
        fn initialize() -> Result<Self> {
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
                .ok()
                .context("initializing the folder picker COM apartment")?;
            Ok(Self)
        }
    }

    struct OwnedCoTaskMemPwstr(PWSTR);

    impl Drop for OwnedCoTaskMemPwstr {
        fn drop(&mut self) {
            // GetDisplayName 把这块任务分配器的缓冲交给调用方,由我们释放。
            unsafe { CoTaskMemFree(Some(self.0.as_ptr() as *const c_void)) };
        }
    }

    impl Drop for ComApartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::HRESULT_CANCELLED;
        use windows::Win32::Foundation::ERROR_CANCELLED;

        /// 取消的 HRESULT 是硬编码字面量。按 `HRESULT_FROM_WIN32` 的定义,
        /// FACILITY_WIN32 那一族是 `0x8007_0000 | 低 16 位错误码`——拿 windows crate
        /// 里真正的 `ERROR_CANCELLED` 反算一遍。写错的后果不显眼:「用户取消」
        /// 会被当成错误记进 stderr,而文件夹静默保持原样。
        #[test]
        fn the_cancel_hresult_matches_error_cancelled() {
            let expected = 0x8007_0000_u32 | ERROR_CANCELLED.0;
            assert_eq!(
                HRESULT_CANCELLED.0 as u32, expected,
                "取消的 HRESULT 与 ERROR_CANCELLED 对不上:取消会被误判成错误"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn a_delivered_path_is_a_choice() {
        assert_eq!(
            outcome_from(Ok(Ok(Some(path("/tmp/work"))))),
            PickOutcome::Chosen(path("/tmp/work"))
        );
    }

    #[test]
    fn no_path_means_the_user_cancelled() {
        assert_eq!(outcome_from(Ok(Ok(None))), PickOutcome::Cancelled);
    }

    #[test]
    fn a_picker_error_is_a_failure_not_a_cancel() {
        let outcome = outcome_from(Ok(Err(anyhow::anyhow!("shell 炸了"))));
        assert!(
            matches!(outcome, PickOutcome::Failed(_)),
            "选择器出错不能当成用户取消——那会静默吞掉故障"
        );
    }

    /// 发送端在给出结果前被丢掉(线程 panic、任务被取消)也是失败,不是取消。
    /// 混成取消的话,选择器崩了看起来就像用户自己按了取消。
    #[test]
    fn a_dropped_sender_is_a_failure_not_a_cancel() {
        let outcome = outcome_from(Err(Canceled));
        assert!(matches!(outcome, PickOutcome::Failed(_)));
    }

    #[test]
    fn multiple_paths_collapse_to_the_first() {
        assert_eq!(
            first_path(Some(vec![path("/a"), path("/b")])),
            Some(path("/a"))
        );
    }

    /// 空表与「没有表」都算取消——单选语义在缝这一侧收干净,调用方不必判空 Vec。
    #[test]
    fn an_empty_selection_is_the_same_as_none() {
        assert_eq!(first_path(Some(vec![])), None);
        assert_eq!(first_path(None), None);
    }

    /// fallback 那条路的选择框配置。它在 Windows 上没人编译过,所以这条测试
    /// (以及 `prompt_options` 的 `cfg(test)`)是它唯一的护栏。
    #[test]
    fn the_fallback_picker_asks_for_one_directory() {
        let options = prompt_options();
        assert!(options.directories, "必须能选目录");
        assert!(!options.files, "不该让用户挑到文件");
        assert!(!options.multiple, "单选:一次点击一次选择");
        assert_eq!(options.prompt.as_deref(), Some(CONFIRM_LABEL));
    }
}
