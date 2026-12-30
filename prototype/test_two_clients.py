"""Manual foreground integration test; starts two scoped child processes."""
import os
from pathlib import Path
import re
import secrets
import socket
import subprocess
import time

root = Path(__file__).resolve().parent
engine = os.environ.get("GODOT", "godot")
def run_pair(mode=None):
    # Reserve two distinct ephemeral ports, then release before launching Godot.
    # A concurrent local program could take a port; the test fails rather than retrying.
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as a, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as b:
        a.bind(("127.0.0.1", 0))
        b.bind(("127.0.0.1", 0))
        ports = [a.getsockname()[1], b.getsockname()[1]]
    session = str(secrets.randbelow(2**62 - 1) + 1)
    processes = []
    try:
        for player in range(2):
            cmd = [engine, "--headless", "--path", str(root / "client"),
                   "--script", "res://net_smoke.gd", "--", str(ports[player]),
                   str(ports[1-player]), session, str(player)]
            if mode:
                cmd.append(mode)
            processes.append(subprocess.Popen(cmd, stdout=subprocess.PIPE,
                                              stderr=subprocess.STDOUT, text=True))
        deadline = time.monotonic() + 25
        checksums = []
        for player, proc in enumerate(processes):
            out, _ = proc.communicate(timeout=max(0.1, deadline-time.monotonic()))
            print(out, end="")
            match = re.search(rf"NET_CLIENT_PASS player={player} frames=180 checksum=([0-9a-f]{{16}}) corrections=\d+ rejected=\d+ checked=176 peer_checked=176", out)
            if proc.returncode != 0 or not match:
                raise RuntimeError(f"Godot client {player} failed: {proc.returncode}")
            checksums.append(match.group(1))
        if checksums[0] != checksums[1]:
            raise RuntimeError("Two-client checksum mismatch")
        print(f"{mode.upper()}_GODOT_CLIENTS=PASS" if mode else "TWO_GODOT_CLIENTS=PASS", checksums[0])
    finally:
        for proc in processes:
            if proc.poll() is None:
                proc.kill()
            proc.wait()

run_pair()
run_pair("custom")
run_pair("late")
run_pair("commands")
run_pair("modern")
run_pair("specials")
run_pair("alternates")
run_pair("profiles")
run_pair("appearance")

# Real wall-clock timeout check; hold the silent remote socket open throughout.
with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as silent, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as local:
    silent.bind(("127.0.0.1", 0))
    local.bind(("127.0.0.1", 0))
    local_port = local.getsockname()[1]
    local.close()
    out = subprocess.run([engine, "--headless", "--path", str(root / "client"),
                          "--script", "res://timeout_smoke.gd", "--",
                          str(local_port), str(silent.getsockname()[1])],
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                         text=True, timeout=12)
    print(out.stdout, end="")
    if out.returncode != 0 or "GODOT_TIMEOUT=PASS" not in out.stdout:
        raise RuntimeError("Godot peer timeout test failed")
