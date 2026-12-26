import concurrent.futures
import contextlib
import os
import signal
import subprocess
import sys
import time

CHECK_SECONDS = 0.2
STOP_SECONDS = 10


def result_of(future):
    while not future.done():
        concurrent.futures.wait([future], timeout=CHECK_SECONDS)
    return future.result(timeout=0)


def completed(futures):
    pending = set(futures)
    while pending:
        concurrent.futures.wait(pending, timeout=CHECK_SECONDS, return_when="FIRST_COMPLETED")
        done = {future for future in pending if future.done()}
        pending -= done
        yield from done


def results_of(futures):
    futures.reverse()
    try:
        while futures:
            yield result_of(futures.pop())
    finally:
        for future in futures:
            future.cancel()


class Pool:
    def __init__(self, workers, stop=None):
        self.executor = concurrent.futures.ThreadPoolExecutor(max_workers=workers)
        self.stop = stop
        self.futures = set()
        self.working = set()

    def submit(self, work, *args, **kwargs):
        future = self.executor.submit(self.perform, work, *args, **kwargs)
        self.futures.add(future)
        future.add_done_callback(self.futures.discard)
        return future

    def perform(self, work, *args, **kwargs):
        job = object()
        self.working.add(job)
        try:
            return work(*args, **kwargs)
        finally:
            self.working.discard(job)

    def map(self, work, items):
        return results_of([self.submit(work, item) for item in items])

    def __enter__(self):
        return self

    def __exit__(self, kind, error, trace):
        if kind is not None and issubclass(kind, KeyboardInterrupt):
            self.abandon()
            return
        try:
            for _ in completed(list(self.futures)):
                pass
            self.executor.shutdown()
        except KeyboardInterrupt:
            self.abandon()
            raise

    def abandon(self):
        self.executor.shutdown(wait=False, cancel_futures=True)
        end = time.monotonic() + STOP_SECONDS
        while self.stop and time.monotonic() < end:
            self.stop(signal.SIGTERM if time.monotonic() < end - STOP_SECONDS / 2 else signal.SIGKILL)
            time.sleep(CHECK_SECONDS)
            if not self.working:
                return


def stop_children(number=signal.SIGTERM):
    try:
        listed = subprocess.run(["ps", "-A", "-o", "pid=,ppid=,stat="], stdout=subprocess.PIPE, text=True, timeout=2).stdout
    except (OSError, subprocess.SubprocessError):
        return False
    children, ended = {}, set()
    for pid, parent, state in (line.split(None, 2) for line in listed.splitlines()):
        children.setdefault(int(parent), []).append(int(pid))
        if state.startswith("Z"):
            ended.add(int(pid))
    tree = [os.getpid()]
    for parent in tree:
        tree += children.get(parent, [])
    found = False
    for pid in tree[1:]:
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.kill(pid, number)
            found = found or pid not in ended
    return found


def run(main):
    try:
        return main()
    except KeyboardInterrupt:
        signal.signal(signal.SIGINT, signal.SIG_DFL)
        end = time.monotonic() + 2
        while stop_children() and time.monotonic() < end:
            time.sleep(CHECK_SECONDS / 4)
        sys.stdout.flush()
        sys.stderr.flush()
        signal.raise_signal(signal.SIGINT)
        sys.exit(130)
