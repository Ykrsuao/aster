//! Linux 的工具可以建立自己的进程组，由独立监督进程收养并回收所有后代。

use std::{
    ffi::OsString,
    io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
};

use anyhow::{Context, Result};
use tokio::process::Child;

use super::LaunchConfig;

pub(crate) struct ProcessTree {
    stop: Option<OwnedFd>,
}

impl ProcessTree {
    pub(crate) fn spawn(mut config: LaunchConfig) -> Result<(Child, Self)> {
        let mut fds = [-1; 2];
        // SAFETY: fds 有两个可写槽；两端初始均不跨 exec 继承。
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
            return Err(io::Error::last_os_error()).context("无法创建 Agent 监督管道");
        }
        // SAFETY: pipe2 成功后将两个独立句柄的所有权交给调用方。
        let read = unsafe { OwnedFd::from_raw_fd(fds[0]) };
        let write = unsafe { OwnedFd::from_raw_fd(fds[1]) };
        let fd = read.as_raw_fd();
        let mut arguments: Vec<OsString> = [
            "-I",
            "-X",
            "utf8",
            "-u",
            "-c",
            include_str!("linux_supervisor.py"),
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        arguments.push(fd.to_string().into());
        arguments.append(&mut config.arguments);
        config.arguments = arguments;
        let mut command = super::command(config);
        // 窗口退出时关闭控制管道；监督进程继续清理，不能在清理中被 kill_on_drop 杀掉。
        command.kill_on_drop(false).process_group(0);
        // SAFETY: fork 后只调用 async-signal-safe 的 fcntl；父进程持有 read 至 spawn 完成。
        unsafe {
            command.pre_exec(move || {
                if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().context("无法启动 Agent 监督进程")?;
        Ok((child, Self { stop: Some(write) }))
    }

    pub(crate) fn terminate(&mut self) -> Result<()> {
        self.stop.take();
        Ok(())
    }

    pub(crate) async fn terminate_and_wait(&mut self) -> Result<()> {
        // 传输层等待的是监督进程；它只有在回收所有后代后才退出。
        self.terminate()
    }
}
