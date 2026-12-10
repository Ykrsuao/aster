"""在 ACP 进程外回收其后代，包括拥有独立进程组的工具。"""

import ctypes
import os
import select
import signal
import subprocess
import sys
import time
from pathlib import Path

PR_SET_CHILD_SUBREAPER = 36


def reap_descendants(children):
    # 子进程退出后会被 subreaper 收养。未被 waitpid 回收的 PID 不会复用。
    while True:
        try:
            while os.waitpid(-1, os.WNOHANG)[0] != 0:
                pass
        except ChildProcessError:
            return
        for pid in children.read_text(encoding="ascii").split():
            try:
                os.kill(int(pid), signal.SIGKILL)
            except ProcessLookupError:
                pass
        time.sleep(0.01)


def main():
    control = int(sys.argv[1])
    os.set_inheritable(control, False)
    # PR_SET_CHILD_SUBREAPER 必须在启动 Agent 之前生效。
    libc = ctypes.CDLL(None, use_errno=True)
    zero = ctypes.c_ulong(0)
    if libc.prctl(PR_SET_CHILD_SUBREAPER, ctypes.c_ulong(1), zero, zero, zero) != 0:
        errno = ctypes.get_errno()
        raise OSError(errno, os.strerror(errno))
    children = Path(f"/proc/self/task/{os.getpid()}/children")
    # 清理依赖可读的 procfs，没有它就不启动 Agent。
    children.read_text(encoding="ascii")
    poll = select.poll()
    poll.register(control, select.POLLIN | select.POLLHUP | select.POLLERR)
    if poll.poll(0):
        return 0
    child = subprocess.Popen([sys.executable, *sys.argv[2:]], start_new_session=True)
    try:
        while (status := child.poll()) is None:
            if poll.poll(50):
                return 1
        return status if status >= 0 else 128 - status
    finally:
        reap_descendants(children)


sys.exit(main())
