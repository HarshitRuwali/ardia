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
    def __init__(self, workers):
        self.executor = concurrent.futures.ThreadPoolExecutor(max_workers=workers)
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
        interrupted = kind is not None and issubclass(kind, KeyboardInterrupt)
        try:
            for _ in completed([] if interrupted else list(self.futures)):
                pass
        except KeyboardInterrupt:
            interrupted = True
            raise
        finally:
            self.executor.shutdown(wait=not interrupted, cancel_futures=interrupted)


def processes():
    try:
        listed = subprocess.run(["ps", "-A", "-o", "pid=,ppid=,stat=,lstart="], stdout=subprocess.PIPE, text=True, timeout=2).stdout
    except (OSError, subprocess.SubprocessError):
        return {}
    rows = (line.split(None, 3) for line in listed.splitlines())
    return {int(pid): (int(parent), started) for pid, parent, state, started in rows if not state.startswith("Z")}


def stop_all(working=()):
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    known = set()
    end = time.monotonic() + STOP_SECONDS
    while time.monotonic() < end:
        listed = processes()
        tree = [os.getpid()]
        for parent in tree:
            tree += [pid for pid, (above, _) in listed.items() if above == parent]
        known.update((pid, listed[pid][1]) for pid in tree[1:])
        found = False
        for pid, started in known:
            if pid in listed and listed[pid][1] == started:
                with contextlib.suppress(ProcessLookupError, PermissionError):
                    os.kill(pid, signal.SIGTERM if time.monotonic() < end - STOP_SECONDS / 2 else signal.SIGKILL)
                    found = True
        if not found and not working:
            return
        time.sleep(CHECK_SECONDS)


def run(main):
    try:
        return main()
    except KeyboardInterrupt:
        stop_all()
        sys.stdout.flush()
        sys.stderr.flush()
        signal.signal(signal.SIGINT, signal.SIG_DFL)
        signal.raise_signal(signal.SIGINT)
        sys.exit(130)
