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
        self.running = set()

    def submit(self, work, *args, **kwargs):
        future = self.executor.submit(work, *args, **kwargs)
        self.running.add(future)
        future.add_done_callback(self.running.discard)
        return future

    def map(self, work, items):
        return results_of([self.submit(work, item) for item in items])

    def __enter__(self):
        return self

    def __exit__(self, kind, error, trace):
        if kind is not None and issubclass(kind, KeyboardInterrupt):
            self.abandon()
            return
        try:
            for _ in completed(list(self.running)):
                pass
            self.executor.shutdown()
        except KeyboardInterrupt:
            self.abandon()
            raise

    def abandon(self):
        self.executor.shutdown(wait=False, cancel_futures=True)
        end = time.monotonic() + STOP_SECONDS
        while self.stop and time.monotonic() < end and (running := list(self.running)):
            self.stop()
            concurrent.futures.wait(running, timeout=CHECK_SECONDS)


def stop_children():
    try:
        listed = subprocess.run(["ps", "-A", "-o", "pid=,ppid="], stdout=subprocess.PIPE, text=True, timeout=STOP_SECONDS).stdout
    except (OSError, subprocess.SubprocessError):
        return
    children = {}
    for pid, parent in (map(int, line.split()) for line in listed.splitlines()):
        children.setdefault(parent, []).append(pid)
    tree = [os.getpid()]
    for parent in tree:
        tree += children.get(parent, [])
    for pid in tree[1:]:
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.kill(pid, signal.SIGTERM)


def run(main):
    try:
        return main()
    except KeyboardInterrupt:
        sys.stdout.flush()
        sys.stderr.flush()
        signal.signal(signal.SIGINT, signal.SIG_DFL)
        signal.raise_signal(signal.SIGINT)
