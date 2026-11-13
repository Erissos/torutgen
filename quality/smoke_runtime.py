"""Verify current component schema, isolated Play controls, shared MCP and standalone player."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
from contracts import TOOL_COUNT, COMPONENT_COUNT, MIN_RUST_TESTS, MIN_PYTHON_TESTS
import subprocess
import tempfile
import time
import uuid
from smoke_studio import Bridge
from smoke_m1 import f32_scene

ROOT = Path(__file__).resolve().parents[1]
CUBE = "00000000-0000-0000-0000-000000000001"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(exe, player, output, backend):
    output.mkdir(parents=True, exist_ok=True)
    checks = []
    clients = []
    with tempfile.TemporaryDirectory(prefix="torutgen-runtime-") as temporary:
        project = Path(temporary) / "runtime.scene.json"
        project.write_bytes((ROOT / "examples/primitive-study.scene.json").read_bytes())
        original = project.read_bytes()
        endpoint = "torutgen-runtime-qa-" + uuid.uuid4().hex
        with (output / "server.log").open("w", encoding="utf-8") as log:
            server = subprocess.Popen([str(exe), "--project", str(project), "--output-dir", str(output), "--backend", backend, "--endpoint", endpoint], stdout=log, stderr=log, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            try:
                time.sleep(1.2)
                assert server.poll() is None, "Studio startup failed"
                a = Bridge(exe, output, project, endpoint)
                clients.append(a)
                tool_count=len(a.rpc("tools/list", {})["result"]["tools"])
                component_count=len(a.tool("component_types")["components"])
                assert tool_count == TOOL_COUNT and component_count == COMPONENT_COUNT
                scene = a.tool("scene_inspect")
                assert scene["schema_version"] == 4 and "components" in scene["entities"][CUBE]
                assert project.read_bytes() == original
                guard = {"project_id": scene["project_id"]}
                a.tool("scene_apply", {**guard, "base_revision": scene["revision"], "commands": [{"op": "set_component", "id": CUBE, "component": {"type": "motion", "data": {"linear_velocity": [1, 0, 0], "angular_velocity_degrees": [0, 60, 0], "input_speed": 2}}}]})
                before = a.tool("scene_inspect")
                a.tool("scene_apply", {**guard, "base_revision": before["revision"], "commands": [{"op": "remove_component", "id": CUBE, "component_type": "motion"}, {"op": "remove_component", "id": CUBE, "component_type": "transform"}]}, fail=True)
                a.tool("scene_apply", {**guard, "base_revision": before["revision"], "commands": [{"op": "set_component", "id": CUBE, "component": {"type": "motion", "data": {"input_speed": -1}}}]}, fail=True)
                assert a.tool("scene_inspect") == before
                a.tool("scene_save", guard)
                backups = list(project.parent.glob("runtime.scene.json.schema2-*.backup.json"))
                assert len(backups) == 1 and backups[0].read_bytes() == original
                source_file = project.read_bytes()
                checks += [f"{tool_count} tool discovery", f"{component_count} typed component schemas", "schema-2 migration is read-only", "schema-2 original backup", "component batch rollback", "component validation"]
                a.tool("viewport_capture", {"name": "edit-world.png"})
                started = a.tool("runtime_play", {**guard, "base_revision": before["revision"]})
                session = {**guard, "session_id": started["session_id"]}
                a.tool("runtime_pause", session)
                baseline = a.tool("runtime_inspect", session)
                tick = a.tool("runtime_status")["tick"]
                time.sleep(0.1)
                assert a.tool("runtime_status")["tick"] == tick
                a.tool("runtime_set_input", {**session, "actions": {"move_x": 1}})
                a.tool("runtime_step", {**session, "ticks": 60})
                moved = a.tool("runtime_inspect", session)
                start_x = baseline["entities"][CUBE]["components"]["transform"]["position"][0]
                moved_x = moved["entities"][CUBE]["components"]["transform"]["position"][0]
                assert abs((moved_x - start_x) - 3) < 0.0001
                assert a.tool("runtime_status")["tick"] == tick + 60
                assert a.tool("scene_inspect") == before and project.read_bytes() == source_file
                a.tool("scene_apply", {**guard, "base_revision": before["revision"], "commands": [{"op": "delete", "id": CUBE}]}, fail=True)
                a.tool("runtime_stop", {**guard, "session_id": str(uuid.uuid4())}, fail=True)
                a.tool("runtime_set_input", {**session, "actions": {"move_x": 2}}, fail=True)
                checks += ["fixed 60-tick movement", "pause is stable", "source world and file unchanged during Play", "edit during Play rejected", "stale session rejected", "invalid input rejected"]
                a.tool("viewport_capture", {"name": "play-world.png"})
                a.tool("studio_capture", {"name": "studio-paused.png"})
                assert sha(output / "edit-world.png") != sha(output / "play-world.png")
                a.close()
                assert server.poll() is None
                b = Bridge(exe, output, project, endpoint)
                clients.append(b)
                assert b.tool("runtime_inspect", session) == moved
                b.tool("runtime_resume", session)
                time.sleep(0.2)
                b.tool("runtime_pause", session)
                assert b.tool("runtime_status")["tick"] > tick + 60
                b.tool("runtime_stop", session)
                assert b.tool("scene_inspect") == before
                status = b.tool("engine_status")
                assert status["gpu"]["validation_ok"]
                checks += ["game GPU capture differs", "paused runtime survives bridge disconnect/reconnect", "native realtime simulation", "Stop restores exact source scene"]
                b.tool("engine_shutdown")
                b.close()
                assert server.wait(timeout=15) == 0
                # Headless MCP and independent player execute the exact same component system.
                h = Bridge(exe, output, project, headless=True)
                clients.append(h)
                started = h.tool("runtime_play", {**guard, "base_revision": before["revision"]})
                hs = {**guard, "session_id": started["session_id"]}
                h.tool("runtime_pause", hs)
                h.tool("runtime_set_input", {**hs, "actions": {"move_x": 1}})
                h.tool("runtime_step", {**hs, "ticks": 120})
                expected = h.tool("runtime_inspect", hs)
                h.close()
                player_report = output / "player-headless.json"
                subprocess.run([str(player), "--project", str(project), "--headless", "--ticks", "120", "--input", '{"move_x":1}', "--report", str(player_report)], check=True, timeout=30, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
                result = json.loads(player_report.read_text(encoding="utf-8"))
                assert f32_scene(result["scene"]) == f32_scene(expected)
                assert result["source_unchanged"]
                checks += ["headless MCP/standalone player scene parity", "standalone player leaves source unchanged"]
                gpu_report = output / "player-gpu.json"
                subprocess.run([str(player), "--project", str(project), "--backend", backend, "--exit-after-frames", "90", "--capture", str(output / "player.png"), "--report", str(gpu_report)], check=True, timeout=30, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
                player_gpu = json.loads(gpu_report.read_text(encoding="utf-8"))
                assert player_gpu["gpu"]["frames"] >= 90 and player_gpu["gpu"]["validation_ok"]
                assert player_gpu["runtime"]["tick"] > 0 and player_gpu["source_unchanged"]
                checks += ["standalone GPU player 90 frames", "player real GPU PNG", "no GPU validation errors"]
                report = {"backend_requested": backend, "checks": checks, "status": status, "player_gpu": player_gpu["gpu"], "studio_sha256": sha(exe), "player_sha256": sha(player), "cargo_lock_sha256": sha(ROOT / "Cargo.lock"), "transcript": [item for client in clients for item in client.transcript]}
                (output / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
                print(json.dumps({k: v for k, v in report.items() if k != "transcript"}, ensure_ascii=False))
            finally:
                for client in clients:
                    client.abort()
                if server.poll() is None:
                    server.terminate()
                    server.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=ROOT / "target/release/torutgen-studio.exe")
    parser.add_argument("--player", type=Path, default=ROOT / "target/release/torutgen-player.exe")
    parser.add_argument("--output", type=Path, default=ROOT / "evidence/runtime/auto")
    parser.add_argument("--backend", choices=["auto", "dx12", "vulkan"], default="auto")
    args = parser.parse_args()
    run(args.exe.resolve(), args.player.resolve(), args.output.resolve(), args.backend)
