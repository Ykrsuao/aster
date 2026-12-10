// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0
//! 在后端执行前绑定整个进程树，保证断连与窗口关闭后能统一回收。

use tokio::process::Command;

use super::LaunchConfig;

pub(crate) use platform::ProcessTree;

fn command(config: LaunchConfig) -> Command {
    let mut command = Command::new(&config.program);
    command
        .args(config.arguments)
        .current_dir(config.workspace)
        .env("PYTHONIOENCODING", "utf-8")
        .envs(config.environment)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    command
}

#[cfg(target_os = "linux")]
#[path = "process_tree/linux.rs"]
mod platform;

#[cfg(windows)]
mod platform {
    use std::io;
    use std::mem::size_of;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::{null, null_mut};
    use std::time::Duration;

    use anyhow::{bail, Context, Result};
    use tokio::process::Child;
    use windows_sys::Win32::Foundation::{FILETIME, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation,
        JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
        TerminateJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{
        GetThreadTimes, OpenThread, ResumeThread, CREATE_NO_WINDOW, CREATE_SUSPENDED,
        THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
    };

    // OwnedHandle 可跨线程，错误与丢弃路径都会关闭 Job；句柄不可继承，
    // 后端无法通过持有它延长进程树寿命。
    pub(crate) struct ProcessTree {
        job: OwnedHandle,
    }

    impl ProcessTree {
        fn new() -> Result<Self> {
            // SAFETY: 空属性创建匿名且不可继承的 Job。
            let handle = unsafe { CreateJobObjectW(null(), null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error()).context("无法创建 Agent Job");
            }
            // SAFETY: CreateJobObjectW 成功后将句柄所有权交给调用方。
            let job = unsafe { OwnedHandle::from_raw_handle(handle) };
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: Job 仍有效，缓冲区类型与信息类一致。
            if unsafe {
                SetInformationJobObject(
                    job.as_raw_handle(),
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            } == 0
            {
                return Err(io::Error::last_os_error()).context("无法配置 Agent Job");
            }
            Ok(Self { job })
        }

        pub(crate) fn spawn(config: super::LaunchConfig) -> Result<(Child, Self)> {
            let tree = Self::new()?;
            let mut command = super::command(config);
            // 先挂起主线程再加入 Job，封住后端提前创建未受管子进程的窗口。
            // 继承的父 Job 正常嵌套，不请求脱离。
            command.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
            let child = command.spawn().context("无法启动 Python ACP 后端")?;
            tree.assign(&child)?;
            resume_primary_thread(child.id().context("无法取得 Agent 进程编号")?)?;
            Ok((child, tree))
        }

        fn assign(&self, child: &Child) -> Result<()> {
            let process = child.raw_handle().context("无法取得 Agent 进程句柄")?;
            // SAFETY: 调用期间两个句柄均有效；没有 UI 限制的空 Job
            // 支持加入已经位于父 Job 中的进程。
            if unsafe { AssignProcessToJobObject(self.job.as_raw_handle(), process) } == 0 {
                return Err(io::Error::last_os_error()).context("无法接管 Agent 进程树");
            }
            Ok(())
        }

        pub(crate) fn terminate(&mut self) -> Result<()> {
            // SAFETY: 持有的 Job 句柄有效，终止范围包含嵌套的子 Job。
            if unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) } == 0 {
                return Err(io::Error::last_os_error()).context("无法终止 Agent 进程树");
            }
            Ok(())
        }

        pub(crate) async fn terminate_and_wait(&mut self) -> Result<()> {
            self.terminate()?;
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
                    // SAFETY: 有效 Job 写入尺寸与类型匹配的缓冲区。
                    if unsafe {
                        QueryInformationJobObject(
                            self.job.as_raw_handle(),
                            JobObjectBasicAccountingInformation,
                            (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                            size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                            null_mut(),
                        )
                    } == 0
                    {
                        return Err(io::Error::last_os_error())
                            .context("无法检查 Agent 进程回收状态");
                    }
                    if info.ActiveProcesses == 0 {
                        return Ok(());
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .context("Agent 子进程未能在终止后退出")?
        }
    }

    fn resume_primary_thread(pid: u32) -> Result<()> {
        // Tokio 只保留进程句柄，主线程需通过公开 API 按最早创建时间查找。
        // 外部软件可能在恢复前注入线程，因此不能依赖 Toolhelp 的枚举顺序。
        // SAFETY: 创建快照不需要借用外部内存。
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error()).context("无法检查已挂起的 Agent");
        }
        // SAFETY: 快照创建成功，调用方接管句柄所有权。
        let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
        let mut entry = THREADENTRY32 {
            dwSize: size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        // SAFETY: 快照有效，条目已填入所需结构尺寸。
        let mut found = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) };
        let mut primary: Option<(u64, OwnedHandle)> = None;
        while found != 0 {
            if entry.th32OwnerProcessID == pid {
                // SAFETY: 只打开目标子进程的线程；持有进程句柄期间
                // PID 不会被复用。
                let thread = unsafe {
                    OpenThread(
                        THREAD_SUSPEND_RESUME | THREAD_QUERY_LIMITED_INFORMATION,
                        0,
                        entry.th32ThreadID,
                    )
                };
                if thread.is_null() {
                    return Err(io::Error::last_os_error()).context("无法打开已挂起的 Agent 线程");
                }
                // SAFETY: OpenThread 成功后将所有权交给调用方。
                let thread = unsafe { OwnedHandle::from_raw_handle(thread) };
                let mut creation = FILETIME::default();
                let mut exit = FILETIME::default();
                let mut kernel = FILETIME::default();
                let mut user = FILETIME::default();
                // SAFETY: 线程句柄具有查询权限，输出在调用期间指向
                // 有效的 FILETIME 值。
                if unsafe {
                    GetThreadTimes(
                        thread.as_raw_handle(),
                        &mut creation,
                        &mut exit,
                        &mut kernel,
                        &mut user,
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error()).context("无法识别 Agent 主线程");
                }
                let created =
                    (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
                if primary
                    .as_ref()
                    .is_none_or(|(earliest, _)| created < *earliest)
                {
                    primary = Some((created, thread));
                }
            }
            entry.dwSize = size_of::<THREADENTRY32>() as u32;
            // SAFETY: 沿用 Thread32First 的有效快照与条目。
            found = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) };
        }
        let (_, thread) = primary.context("找不到已挂起的 Agent 主线程")?;
        // SAFETY: 最早创建的是初始挂起的主线程。
        let count = unsafe { ResumeThread(thread.as_raw_handle()) };
        if count == u32::MAX {
            return Err(io::Error::last_os_error()).context("无法恢复 Agent 进程");
        }
        if count != 1 {
            bail!("Agent 主线程的挂起计数异常：{count}");
        }
        Ok(())
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
mod platform {
    use std::io;

    use anyhow::{Context, Result};
    use tokio::process::Child;

    pub(crate) struct ProcessTree {
        group: i32,
        terminated: bool,
    }

    impl ProcessTree {
        pub(crate) fn spawn(config: super::LaunchConfig) -> Result<(Child, Self)> {
            // exec 前设置进程组，后代从开始执行时就继承独立组。
            let mut command = super::command(config);
            command.process_group(0);
            let child = command.spawn().context("无法启动 Python ACP 后端")?;
            let group = child.id().context("无法取得 Agent 进程编号")? as i32;
            Ok((
                child,
                Self {
                    group,
                    terminated: false,
                },
            ))
        }

        pub(crate) fn terminate(&mut self) -> Result<()> {
            if !self.terminated {
                // SAFETY: 正 PID 来自本模块创建的子进程；取负数仅定位
                // 该子进程所属的独立进程组。
                if unsafe { libc::kill(-self.group, libc::SIGKILL) } != 0 {
                    let error = io::Error::last_os_error();
                    if error.raw_os_error() != Some(libc::ESRCH) {
                        return Err(error).context("无法终止 Agent 进程组");
                    }
                }
                self.terminated = true;
            }
            Ok(())
        }

        pub(crate) async fn terminate_and_wait(&mut self) -> Result<()> {
            // 传输层等待直接子进程；后代由接管它们的新父进程回收，
            // 不能用进程组仍存在来判断存活，否则会把僵尸进程算进去。
            self.terminate()
        }
    }

    impl Drop for ProcessTree {
        fn drop(&mut self) {
            let _ = self.terminate();
        }
    }
}
