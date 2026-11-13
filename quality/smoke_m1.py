"""Exercise the compiled engine over its real MCP stdio interface (no model/API key)."""
from __future__ import annotations
import argparse
import base64
import hashlib
import json
from pathlib import Path
import queue
import struct
import subprocess
import tempfile
import threading
import time


class Client:
    def __init__(self, executable, output, project, backend, headless=False):
        args = [str(executable), "--mcp", "--output-dir", str(output), "--project", str(project), "--backend", backend]
        if headless:
            args.append("--headless")
        self.log = (output / ("headless" if headless else backend)).with_suffix(".stderr.log").open("w", encoding="utf-8")
        self.process = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log, text=True, encoding="utf-8", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        self.responses = queue.Queue()
        self.next_id = 0
        self.transcript = []
        threading.Thread(target=self._read, daemon=True).start()
        response = self.rpc("initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "torutgen-smoke", "version": "1"}})
        assert response["result"]["capabilities"]["tools"]["listChanged"] is False
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        self.process.stdin.flush()

    def _read(self):
        for line in self.process.stdout:
            self.responses.put(line)

    def rpc(self, method, params):
        self.next_id += 1
        request = {"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params}
        self.process.stdin.write(json.dumps(request) + "\n")
        self.process.stdin.flush()
        try:
            line = self.responses.get(timeout=30)
        except queue.Empty as exc:
            raise AssertionError(f"Engine response timeout; exit={self.process.poll()}") from exc
        response = json.loads(line)
        assert response["id"] == self.next_id, response
        summary = json.loads(line)
        for item in summary.get("result", {}).get("content", []):
            if item["type"] == "image":
                raw = base64.b64decode(item.pop("data"), validate=True)
                assert raw[:8] == b"\x89PNG\r\n\x1a\n"
                item["png_bytes"] = len(raw)
                item["sha256"] = hashlib.sha256(raw).hexdigest()
        self.transcript.append({"request": request, "response": summary})
        return response

    def tool(self, name, args=None, fail=False):
        result = self.rpc("tools/call", {"name": name, "arguments": args or {}})["result"]
        assert result["isError"] == fail, result
        return result if fail else result["structuredContent"]

    def close(self):
        if self.process.poll() is None:
            self.tool("engine_shutdown")
            self.process.stdin.close()
            assert self.process.wait(timeout=15) == 0
        self.log.close()

    def abort(self):
        if self.process.poll() is None:
            self.process.terminate()
            self.process.wait(timeout=10)
        self.log.close()


def f32_scene(value):
    """Compare scene semantics using its declared f32 numeric representation."""
    if isinstance(value, float):
        return struct.unpack("f", struct.pack("f", value))[0]
    if isinstance(value, list):
        return [f32_scene(item) for item in value]
    if isinstance(value, dict):
        return {key: f32_scene(item) for key, item in value.items()}
    return value


def run(executable, output, backend):
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="torutgen-m1-") as temp:
        project = Path(temp) / "scene.json"
        client = Client(executable, output, project, backend)
        try:
            assert len(client.rpc("tools/list", {})["result"]["tools"]) == 9
            scene = client.tool("scene_inspect")
            cube_id = "00000000-0000-0000-0000-000000000001"
            assert scene["revision"] == 0 and cube_id in scene["cubes"]
            client.tool("viewport_capture", {"name": f"{backend}-cube.png"})
            preview = client.tool("scene_apply", {"base_revision": 0, "dry_run": True, "commands": [{"op": "set_color", "id": cube_id, "color": [0.9, 0.1, 0.04]}]})
            assert preview["scene"]["revision"] == 1
            assert client.tool("scene_inspect") == scene
            client.tool("scene_apply", {"base_revision": 9, "commands": [{"op": "delete", "id": cube_id}]}, fail=True)
            client.tool("scene_apply", {"base_revision": 0, "commands": [{"op": "set_color", "id": cube_id, "color": [1, 0, 0]}, {"op": "delete", "id": "00000000-0000-0000-0000-000000000000"}]}, fail=True)
            assert client.tool("scene_inspect") == scene
            client.tool("scene_inspect", {"unexpected": True}, fail=True)
            client.tool("viewport_capture", {"name": "../escape.png"}, fail=True)
            client.tool("scene_apply", {"base_revision": 0, "commands": [
                {"op": "set_transform", "id": cube_id, "transform": {"rotation_degrees": [0, 25, 0]}},
                {"op": "spawn_cube", "id": "00000000-0000-0000-0000-000000000002", "name": "Agent cube", "transform": {"position": [2.8, -0.4, 0.0], "scale": [0.6, 0.6, 0.6]}, "color": [0.9, 0.30, 0.08]},
            ]})
            assert len(client.tool("scene_inspect")["cubes"]) == 2
            client.tool("viewport_capture", {"name": f"{backend}-agent-edit.png"})
            client.tool("scene_undo", {"base_revision": 1})
            assert client.tool("scene_inspect")["cubes"] == scene["cubes"]
            client.tool("scene_redo", {"base_revision": 2})
            persisted = client.tool("scene_inspect")
            assert persisted["revision"] == 3
            client.tool("scene_save")
            assert f32_scene(json.loads(project.read_text(encoding="utf-8"))) == f32_scene(persisted)
            for index in range(20):
                width, height = 640 + index * 16, 480 + index * 8
                client.tool("viewport_resize", {"width": width, "height": height})
                deadline = time.monotonic() + 5
                while client.tool("engine_status")["gpu"]["surface_size"] != [width, height]:
                    assert time.monotonic() < deadline, "Native resize did not complete"
                    time.sleep(0.02)
            deadline = time.monotonic() + 15
            status = client.tool("engine_status")
            while status["gpu"]["frames"] < 300:
                assert time.monotonic() < deadline, "Presentation stalled"
                time.sleep(0.2)
                status = client.tool("engine_status")
            assert status["gpu"]["validation_ok"]
            assert status["gpu"]["reconfigurations"] >= 20
            client.close()
            reopened = Client(executable, output, project, backend, headless=True)
            try:
                assert reopened.tool("scene_inspect") == persisted
                reopened.close()
            finally:
                reopened.abort()
            report = {"backend_requested": backend, "status": status, "native_resize_cycles": 20, "checks": ["MCP initialization/tools", "GPU cube capture", "image content returned", "dry-run no mutation", "stale revision rejected", "failed batch atomic", "unknown argument rejected", "capture traversal rejected", "agent edits visible", "undo/redo", "save/reopen parity", "20 native resizes", "300 presented frames", "no GPU validation errors"], "transcript": client.transcript}
            report["executable_sha256"] = hashlib.sha256(executable.read_bytes()).hexdigest()
            report["cargo_lock_sha256"] = hashlib.sha256((Path(__file__).resolve().parents[1] / "Cargo.lock").read_bytes()).hexdigest()
            (output / f"{backend}-report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            print(json.dumps({key: value for key, value in report.items() if key != "transcript"}, ensure_ascii=False))
        finally:
            client.abort()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=Path("target/release/torutgen-studio.exe"))
    parser.add_argument("--output", type=Path, default=Path("evidence/m1"))
    parser.add_argument("--backend", choices=["auto", "dx12", "vulkan"], default="auto")
    options = parser.parse_args()
    run(options.exe.resolve(), options.output.resolve(), options.backend)
