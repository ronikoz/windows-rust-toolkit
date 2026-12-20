"""Test the unmodified app from the ZIP. No test server ships in the app."""
from contextlib import ExitStack
import os
from pathlib import Path
import subprocess
import sys

bundle = Path(sys.argv[1]).resolve()
output = Path(sys.argv[2]).resolve()
entry = bundle / "Contents/MacOS/RemoteManager"
if os.environ.get("GITHUB_ACTIONS") == "true":
    # Exercise normal Launch Services startup in a clean runner account.
    launcher = output / "launch-check"
    subprocess.run(["swiftc", str(Path(__file__).with_name("launch.swift")), "-o", str(launcher)],
                   check=True, timeout=120)
    subprocess.run([str(launcher), str(bundle)], check=True, timeout=35)

with ExitStack() as stack:
    args = [str(entry), "--self-test"]
    servers = []
    for _ in range(2):
        server = stack.enter_context(subprocess.Popen(
            [os.environ["SSH_FIXTURE"], "--ignored", "--exact",
             "ssh_session::tests::gui_echo", "--nocapture"],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True))
        stack.callback(server.kill)
        servers.append(server)
        for line in server.stdout:
            if "WRT_FIXTURE " in line:
                port, fingerprint = line.split("WRT_FIXTURE ", 1)[1].split()
                args.extend([port, fingerprint])
                break
        else:
            sys.exit("Missing SSH fixture")
    subprocess.run(args, cwd=output, timeout=60, check=True)
    for server in servers:
        if server.wait(timeout=10):
            sys.exit("SSH fixture failed")
    for name in ["login", "compact-login", "split", "compact-split"]:
        if not (output / (name + ".png")).stat().st_size:
            sys.exit("Missing UI evidence")
