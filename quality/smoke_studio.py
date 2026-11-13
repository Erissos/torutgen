"""Real GPU Studio + independent MCP bridges, shared state and crash recovery."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import time
import uuid
from smoke_m1 import Client, f32_scene


class Bridge(Client):
    def __init__(self, executable, output, project, endpoint=None, headless=False, read_only=False):
        args = [str(executable), "--mcp", "--output-dir", str(output), "--project", str(project)]
        if endpoint:
            args += ["--connect", endpoint]
        if headless:
            args += ["--headless"]
        if read_only:
            args += ["--read-only"]
        self.log = (output / f"bridge-{uuid.uuid4().hex}.log").open("w", encoding="utf-8")
        self.process = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log,
                                        text=True, encoding="utf-8", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        self.responses = queue.Queue()
        self.next_id = 0
        self.transcript = []
        threading.Thread(target=self._read, daemon=True).start()
        self.rpc("initialize", {"protocolVersion": "2025-11-25", "clientInfo": {"name": "Studio QA", "version": "2"}, "capabilities": {}})

    def close(self):
        if self.process.poll() is None:
            self.process.stdin.close()
            assert self.process.wait(timeout=15) == 0
        self.log.close()


def run(executable, output, backend):
    output.mkdir(parents=True, exist_ok=True)
    clients = []
    servers = []
    server_logs = []
    checks = []
    with tempfile.TemporaryDirectory(prefix="torutgen-studio-") as temp:
        project = Path(temp) / "test.scene.json"
        endpoint = "torutgen-qa-" + uuid.uuid4().hex

        def start():
            log = (output / f"server-{len(servers)}.log").open("w", encoding="utf-8")
            server_logs.append(log)
            server = subprocess.Popen([str(executable), "--project", str(project), "--output-dir", str(output),
                                       "--backend", backend, "--endpoint", endpoint], stdout=log, stderr=log,
                                      creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            servers.append(server)
            time.sleep(1.5)
            assert server.poll() is None, (output / f"server-{len(servers)-1}.log").read_text(encoding="utf-8")
            return server

        def attach(headless=False):
            client = Bridge(executable, output, project, None if headless else endpoint, headless)
            clients.append(client)
            return client

        try:
            server = start()
            a, b = attach(), attach()
            tool_count=len(a.rpc("tools/list", {})["result"]["tools"])
            assert tool_count >= 19
            scene = a.tool("scene_inspect")
            pid = scene["project_id"]
            cube = "00000000-0000-0000-0000-000000000001"
            group, sphere, plane, blue = [str(uuid.uuid4()) for _ in range(4)]
            guard = {"project_id": pid}

            def apply(client, commands, **extra):
                current = client.tool("scene_inspect")
                return client.tool("scene_apply", {**guard, "base_revision": current["revision"], "commands": commands, **extra})

            preview = apply(a, [{"op": "rename", "id": cube, "name": "Preview"}], dry_run=True)
            assert preview["scene"]["revision"] == 1
            assert a.tool("scene_inspect") == scene
            a.tool("scene_apply", {**guard, "base_revision": 0, "commands": [{"op": "rename", "id": cube, "name": "bad"}, {"op": "delete", "id": str(uuid.uuid4())}]}, fail=True)
            assert a.tool("scene_inspect") == scene
            commands = [
                {"op": "rename", "id": cube, "name": "Copper monolith"},
                {"op": "set_color", "id": cube, "color": [0.87, 0.31, 0.12]},
                {"op": "set_transform", "id": cube, "transform": {"position": [0, 0.4, 0], "scale": [0.65, 1.5, 0.65], "rotation_degrees": [0, 25, 0]}},
                {"op": "spawn_entity", "id": group, "kind": "empty", "name": "Primitive study"},
                {"op": "spawn_entity", "id": sphere, "parent": group, "kind": "sphere", "name": "Teal sphere", "color": [0.07, 0.67, 0.64], "transform": {"position": [2.4, -0.25, 0], "scale": [0.85, 0.85, 0.85]}},
                {"op": "spawn_entity", "id": plane, "kind": "plane", "name": "Stage", "color": [0.15, 0.19, 0.25], "transform": {"position": [0, -1.0, 0], "scale": [5, 1, 4]}},
                {"op": "spawn_entity", "id": blue, "kind": "cube", "name": "Blue block", "color": [0.15, 0.35, 0.79], "transform": {"position": [-2.5, -0.4, 0], "scale": [0.7, 0.7, 0.7], "rotation_degrees": [0, -20, 0]}},
                {"op": "set_camera", "camera": {"yaw_degrees": 25, "pitch_degrees": 21, "distance": 14, "target": [0, 0, 0]}},
            ]
            args = {**guard, "base_revision": 0, "commands": commands, "idempotency_key": "scene-build-1"}
            result = a.tool("scene_apply", args)
            assert b.tool("scene_apply", args) == result
            assert b.tool("scene_inspect")["revision"] == 1
            checks += [f"{tool_count} MCP tools", "two independent clients share canonical project", "dry-run", "atomic failed batch", "idempotent replay"]
            a.close()
            assert server.poll() is None
            a = attach()
            assert a.tool("scene_inspect") == b.tool("scene_inspect")
            checks.append("disconnect and reconnect preserve Studio and state")
            a.tool("scene_apply", {**guard, "base_revision": 0, "commands": [{"op": "delete", "id": cube}]}, fail=True)
            a.tool("scene_apply", {"project_id": str(uuid.uuid4()), "base_revision": 1, "commands": [{"op": "delete", "id": cube}]}, fail=True)
            a.tool("scene_apply", {**guard, "base_revision": 1, "commands": [{"op": "set_parent", "id": group, "parent": sphere}]}, fail=True)
            a.tool("scene_apply", {**guard, "base_revision": 1, "commands": [{"op": "set_visible", "id": cube, "visible": "yes"}]}, fail=True)
            a.tool("scene_open", {**guard, "filename": "../outside.scene.json"}, fail=True)
            checks += ["stale revision and wrong project rejected", "hierarchy cycle rejected", "schema types and path traversal rejected"]
            copy_id = str(uuid.uuid4())
            apply(a, [{"op": "duplicate", "id": group, "new_id": copy_id}])
            assert len(b.tool("scene_inspect")["entities"]) == 7
            apply(a, [{"op": "delete", "id": copy_id}])
            current = a.tool("scene_inspect")
            a.tool("scene_undo", {**guard, "base_revision": current["revision"]})
            assert len(b.tool("scene_inspect")["entities"]) == 7
            a.tool("scene_redo", {**guard, "base_revision": a.tool("scene_inspect")["revision"]})
            a.tool("editor_select", {**guard, "ids": [cube, sphere]})
            assert len(b.tool("editor_inspect")["selection"]) == 2
            checks += ["subtree clone/delete", "shared undo/redo", "shared multi-selection"]
            for index in range(20):
                w, h = 1200 + index * 16, 760 + index * 8
                a.tool("viewport_resize", {"width": w, "height": h})
                deadline = time.monotonic() + 5
                while a.tool("engine_status")["gpu"]["surface_size"] != [w, h]:
                    assert time.monotonic() < deadline
                    time.sleep(0.03)
            a.tool("viewport_resize", {"width": 1600, "height": 1000})
            time.sleep(0.2)
            a.tool("editor_select", {**guard, "ids": [cube]})
            a.tool("viewport_capture", {"name": "scene.png", "width": 1600, "height": 1000})
            a.tool("studio_capture", {"name": "studio.png"})
            a.tool("scene_save", guard)
            saved = a.tool("scene_inspect")
            assert f32_scene(json.loads(project.read_text(encoding="utf-8"))) == f32_scene(saved)
            deadline = time.monotonic() + 25
            while a.tool("engine_status")["gpu"]["frames"] < 300:
                assert time.monotonic() < deadline
                time.sleep(0.2)
            status = a.tool("engine_status")
            assert status["gpu"]["validation_ok"]
            checks += ["20 native resizes", "300 presented frames", "GPU viewport and full Studio PNGs", "no GPU validation errors", "explicit save parity"]
            headless = attach(headless=True)
            assert headless.tool("scene_inspect") == saved
            headless.close()
            checks.append("headless reopen parity")
            original = project.read_bytes()
            apply(a, [{"op": "rename", "id": cube, "name": "Recovered after forced stop"}])
            a.tool("scene_checkpoint", guard)
            assert project.read_bytes() == original
            # Terminate only the server created by this test, after a successful checkpoint.
            server.terminate()
            server.wait(timeout=10)
            a.abort()
            b.abort()
            server = start()
            c = attach()
            assert c.tool("recovery_status")["available"] is True
            c.tool("recovery_restore", {"project_id": c.tool("scene_inspect")["project_id"]})
            recovered = c.tool("scene_inspect")
            assert recovered["entities"][cube]["name"] == "Recovered after forced stop"
            assert project.read_bytes() == original
            c.tool("scene_save", {"project_id": recovered["project_id"]})
            checks += ["forced-stop recovery", "recovery does not overwrite source before explicit save"]
            c.tool("engine_shutdown")
            c.close()
            assert server.wait(timeout=15) == 0
            report = {"backend_requested": backend, "status": status, "checks": checks, "native_resize_cycles": 20,
                      "executable_sha256": hashlib.sha256(executable.read_bytes()).hexdigest(),
                      "cargo_lock_sha256": hashlib.sha256((Path(__file__).resolve().parents[1] / "Cargo.lock").read_bytes()).hexdigest(),
                      "transcript": [item for client in clients for item in client.transcript]}
            (output / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            print(json.dumps({k: v for k, v in report.items() if k != "transcript"}, ensure_ascii=False))
        finally:
            for client in clients:
                client.abort()
            for server in servers:
                if server.poll() is None:
                    server.terminate()
                    server.wait(timeout=10)
            for log in server_logs:
                log.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=Path("target/release/torutgen-studio.exe"))
    parser.add_argument("--output", type=Path, default=Path("evidence/studio/auto"))
    parser.add_argument("--backend", choices=["auto", "dx12", "vulkan"], default="auto")
    args = parser.parse_args()
    run(args.exe.resolve(), args.output.resolve(), args.backend)
