"""Start an isolated Horizon client and drive only its private control socket."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time


def wait_for(description, probe, timeout=15):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        result = probe()
        if result:
            return result
        time.sleep(0.1)
    raise TimeoutError(description)


def options(game, language="en_us"):
    (game / "options.txt").write_text(
        f"lang:{language}\npauseOnLostFocus:false\ntutorialStep:none\n"
    )


def client(binary, game, world, target, flags, log, *, journal_debug=False):
    """The caller owns game so two successive launches can share the save."""
    def launch(sock):
        args = f"{flags} --control --control-socket {sock}"
        return ["make", target, f"GAME_DIR={game}", f"WORLD={world}", f"GAME_ARGS={args}"]

    return controlled(binary, launch, log, journal_debug=journal_debug)


@contextmanager
def controlled(binary, launch, log, *, journal_debug=False):
    """Give each client a private endpoint, process group and log."""
    with tempfile.TemporaryDirectory(dir="/tmp") as sockets:
        sock = Path(sockets) / "game.sock"

        def ctl(*args):
            cmd = [binary, "--socket", str(sock), "--timeout", "100", *map(str, args)]
            r = subprocess.run(cmd, capture_output=True, text=True, timeout=110)
            # macOS can temporarily stop presenting a covered window. Retry
            # only the read-only capture, never the clicks that preceded it.
            if r.returncode and args[0] == "screenshot" and "(occluded)" in r.stdout + r.stderr:
                r = subprocess.run(cmd, capture_output=True, text=True, timeout=110)
            if r.returncode:
                raise RuntimeError(f"{args}: {r.stderr} {r.stdout}")
            return json.loads(r.stdout)

        env = os.environ.copy()
        env["CIVILIZATION_JOURNAL_DEBUG"] = str(int(journal_debug))
        # Only the explicit launch flag opts the disposable game into GameTests.
        env.pop("HORIZON_GAME_TESTS", None)
        # Bind test worlds to IPv4 localhost and suppress LAN announcements.
        env["HORIZON_TEST_LOOPBACK"] = "1"
        with log.open("w") as stream:
            proc = subprocess.Popen(
                launch(sock),
                env=env,
                stdout=stream, stderr=subprocess.STDOUT, start_new_session=True,
            )

        def started():
            if proc.poll() is not None:
                raise RuntimeError(f"client exited during startup, see {log}\n{log.read_text()[-1500:]}")
            return sock.exists()

        try:
            wait_for(f"client startup failed, see {log}", started, 180)
            yield ctl
        finally:
            if proc.poll() is None:
                try:
                    if sock.exists():
                        ctl("quit")
                    proc.wait(timeout=20)
                finally:
                    if proc.poll() is None:
                        os.killpg(proc.pid, signal.SIGTERM)
                        proc.wait(timeout=10)
        if proc.returncode:
            raise RuntimeError(f"client exited {proc.returncode}, see {log}")
