import curses
import fcntl
import os
import pty
import select
import struct
import subprocess
import sys
import termios
from time import monotonic

import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

from terminal_roguelite.game import new_run
from terminal_roguelite.terminal import TerminalKeys, render_terminal
from terminal_roguelite.web import create_app

ORIGIN = {"origin": "http://testserver"}


def test_web_shell_health_and_assets():
    with TestClient(create_app()) as client:
        assert client.get("/health").json() == {"status": "ok"}
        assert "Hollow Crown" in client.get("/").text
        for path in ("game.css", "game.js", "arena.js", "crown.svg"):
            assert client.get(f"/assets/{path}").status_code == 200


def test_websocket_runs_are_independent():
    with (
        TestClient(create_app()) as client,
        client.websocket_connect("/play", headers=ORIGIN) as left,
        client.websocket_connect("/play", headers=ORIGIN) as right,
    ):
        initial = left.receive_json()
        left.send_json({"move": [1, 0], "aim": [0, -1], "mode": "ranged"})
        snapshots = [left.receive_json() for _ in range(5)]
        assert any(view["player"][0] > initial["player"][0] for view in snapshots)
        assert any(
            view["mode"] == "ranged" and view["projectiles"] for view in snapshots
        )
        other = right.receive_json()
        assert other["mode"] == "melee"
        assert other["player"] == [2, 7]


def test_websocket_rejects_cross_origin_and_binary_messages():
    with TestClient(create_app()) as client:
        with (
            pytest.raises(WebSocketDisconnect),
            client.websocket_connect(
                "/play", headers={"origin": "https://example.test"}
            ),
        ):
            pass
        with client.websocket_connect("/play", headers=ORIGIN) as socket:
            socket.receive_json()
            socket.send_bytes(b"binary")
            with pytest.raises(WebSocketDisconnect) as closed:
                while True:
                    socket.receive_json()
            assert closed.value.code == 1003


def test_terminal_keys_keep_move_and_aim_separate():
    run = new_run(1)
    keys = TerminalKeys()
    controls = keys.controls([ord("d"), curses.KEY_UP], 10.0, run)
    assert controls.move.x == 1
    assert controls.aim.y == -1
    assert keys.controls([], 10.5, run).aim.y == 0
    assert "HOLLOW CROWN" in render_terminal(run, keys)[0]


def test_terminal_runs_in_pty_and_restores_settings():
    master, slave = pty.openpty()
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 26, 90, 0, 0))
        settings = termios.tcgetattr(slave)
        with subprocess.Popen(
            [
                sys.executable,
                "-c",
                "from terminal_roguelite.terminal import main; main()",
                "--seed",
                "8",
            ],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            env={**os.environ, "TERM": "xterm"},
        ) as process:
            try:
                output = b""
                deadline = monotonic() + 5.0
                while monotonic() < deadline and b"HOLLOW CROWN" not in output:
                    if select.select([master], [], [], 0.1)[0]:
                        output += os.read(master, 16384)
                assert b"HOLLOW CROWN" in output
                os.write(master, b"x")
                assert process.wait(timeout=5) == 0
                assert termios.tcgetattr(slave) == settings
            finally:
                if process.poll() is None:
                    process.kill()
    finally:
        os.close(slave)
        os.close(master)
