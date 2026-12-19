#!/usr/bin/env python3
"""Only installed in the temporary UI test directory. Never shipped."""
import json
import os
from pathlib import Path
import subprocess
import sys

if sys.argv[1:] != ["--loopback"]:
    sys.exit("The test executable only accepts --loopback")
here = Path(__file__).resolve().parent
with subprocess.Popen([os.environ["SSH_FIXTURE"], "--ignored", "--exact",
                       "ssh_session::tests::gui_echo", "--nocapture"],
                      stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True) as server:
    try:
        for line in server.stdout:
            if "WRT_FIXTURE " in line:
                port, fingerprint = line.split("WRT_FIXTURE ", 1)[1].split()
                break
        else:
            sys.exit("Missing SSH fixture")
        with subprocess.Popen([here / "client"], stdin=subprocess.PIPE) as client:
            try:
                login = dict(host="127.0.0.1", port=int(port), user="fixture",
                             password="synthetic", fingerprint=fingerprint)
                client.stdin.write(json.dumps(login).encode() + b"\n")
                client.stdin.flush()
                for line in sys.stdin.buffer:
                    client.stdin.write(line)
                    client.stdin.flush()
                client.stdin.close()
                if client.wait(timeout=5):
                    sys.exit("Worker failed")
            finally:
                if client.poll() is None:
                    client.kill()
        if server.wait(timeout=5):
            sys.exit("Echo server failed")
    finally:
        if server.poll() is None:
            server.kill()
