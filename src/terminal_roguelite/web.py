"""HTTP server and independent WebSocket games."""

import argparse
import asyncio
import json
import os
from contextlib import suppress
from dataclasses import dataclass, field
from math import isfinite
from pathlib import Path
from secrets import randbits
from time import monotonic
from typing import cast
from urllib.parse import urlsplit

import uvicorn
from fastapi import FastAPI, WebSocket, WebSocketDisconnect
from fastapi.responses import FileResponse
from fastapi.staticfiles import StaticFiles

from terminal_roguelite.game import new_run, step_run, view_run
from terminal_roguelite.model import DT, MATERIALS, SLOTS, Controls, Mode, Slot, Vector

ASSETS = Path(__file__).with_name("static")
MAX_SESSIONS = 32


@dataclass
class SessionInput:
    move: Vector = field(default_factory=Vector)
    aim: Vector = field(default_factory=Vector)
    mode: Mode | None = None
    equip: tuple[Slot, str] | None = None
    restart: bool = False
    last_message: float = 0

    def read(self) -> Controls:
        active = monotonic() - self.last_message <= 0.3
        controls = Controls(
            self.move if active else Vector(),
            self.aim if active else Vector(),
            self.mode,
            self.equip,
            self.restart,
        )
        self.mode = self.equip = None
        self.restart = False
        return controls


def create_app() -> FastAPI:
    app = FastAPI(docs_url=None, redoc_url=None, openapi_url=None)
    app.mount("/assets", StaticFiles(directory=ASSETS), name="assets")
    active_sessions = 0

    @app.get("/")
    async def index() -> FileResponse:
        return FileResponse(ASSETS / "index.html")

    @app.get("/health")
    async def health() -> dict[str, str]:
        return {"status": "ok"}

    @app.websocket("/play")
    async def play(socket: WebSocket) -> None:
        nonlocal active_sessions
        if not _same_origin(socket) or active_sessions >= MAX_SESSIONS:
            await socket.close(code=1008)
            return
        active_sessions += 1
        try:
            await socket.accept()
            await _play(socket)
        except WebSocketDisconnect:
            pass
        finally:
            active_sessions -= 1

    return app


def main() -> None:
    parser = argparse.ArgumentParser(description="Serve the Hollow Crown web game.")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=os.environ.get("PORT", "8000"))
    options = parser.parse_args()
    uvicorn.run(
        create_app(),
        host=options.host,
        port=options.port,
        ws="websockets-sansio",
        ws_max_size=1024,
    )


async def _play(socket: WebSocket) -> None:
    run = new_run(randbits(32))
    inputs = SessionInput()
    reader = asyncio.create_task(_receive(socket, inputs))
    loop = asyncio.get_running_loop()
    tick = loop.time()
    try:
        while not reader.done():
            await socket.send_json(view_run(run))
            tick = max(tick + DT, loop.time())
            await asyncio.wait((reader,), timeout=max(0, tick - loop.time()))
            if not reader.done():
                step_run(run, inputs.read())
        await reader
    finally:
        reader.cancel()
        with suppress(asyncio.CancelledError, WebSocketDisconnect):
            await reader


async def _receive(socket: WebSocket, inputs: SessionInput) -> None:
    while True:
        event = await socket.receive()
        if event["type"] == "websocket.disconnect":
            return
        message = event.get("text")
        if message is None:
            await socket.close(code=1003)
            return
        if len(message) > 1024:
            await socket.close(code=1009)
            return
        try:
            packet = json.loads(message)
        except (json.JSONDecodeError, RecursionError):
            await socket.close(code=1007)
            return
        if not isinstance(packet, dict):
            await socket.close(code=1007)
            return
        _apply_packet(inputs, packet)


def _apply_packet(inputs: SessionInput, packet: dict) -> None:
    if "move" in packet and "aim" in packet:
        inputs.move = _vector(packet["move"])
        inputs.aim = _vector(packet["aim"])
        inputs.last_message = monotonic()
    mode = packet.get("mode")
    if mode in ("melee", "ranged"):
        inputs.mode = cast(Mode, mode)
    equip = packet.get("equip")
    if isinstance(equip, list) and len(equip) == 2:
        slot, material = equip
        if slot in SLOTS and isinstance(material, str) and material in MATERIALS:
            inputs.equip = (cast(Slot, slot), material)
    if packet.get("restart") is True:
        inputs.restart = True


def _vector(raw: object) -> Vector:
    if not isinstance(raw, list) or len(raw) != 2:
        return Vector()
    x, y = raw
    if not (_axis(x) and _axis(y)):
        return Vector()
    return Vector(x, y)


def _axis(value: object) -> bool:
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and -1 <= value <= 1
        and isfinite(value)
    )


def _same_origin(socket: WebSocket) -> bool:
    try:
        origin = urlsplit(socket.headers.get("origin", ""))
    except ValueError:
        return False
    return origin.scheme in ("https", "http") and origin.netloc == socket.headers.get(
        "host"
    )
