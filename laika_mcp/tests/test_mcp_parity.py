"""End-to-end JSON-RPC 2.0 MCP, 3-way `.laika`/`.session` parity, `.pb` volume, screenshot, Stage, Course & Skills tests.

Runnable with either:
- `PYTHONPATH=laika_mcp/src python3 -m unittest discover -s laika_mcp/tests -v`
- `pytest laika_mcp/tests`
"""

from __future__ import annotations

import inspect
import json
import pathlib
import struct
import subprocess
import sys
import tempfile
import unittest

TESTS_DIR = pathlib.Path(__file__).resolve().parent
MCP_ROOT = TESTS_DIR.parent
SRC_DIR = MCP_ROOT / "src"
if str(SRC_DIR) not in sys.path:
    sys.path.insert(0, str(SRC_DIR))

from laika_mcp import ViewerCliClient  # noqa: E402
from laika_mcp import create_server  # noqa: E402
from laika_mcp import find_cli_binary  # noqa: E402
from laika_mcp.catalog import list_stage_decks  # noqa: E402

LAIKA_ROOT = MCP_ROOT.parent
FLOOR_FIXTURE = LAIKA_ROOT / "laika_viewer" / "assets" / "scenes" / "view_floor.pb"


def _varint(n: int) -> bytes:
    out = bytearray()
    val = n
    while val >= 0x80:
        out.append((val & 0x7F) | 0x80)
        val >>= 7
    out.append(val)
    return bytes(out)


def _pb_ld(field: int, payload: bytes) -> bytes:
    return _varint((field << 3) | 2) + _varint(len(payload)) + payload


def _pb_f64(field: int, val: float) -> bytes:
    return _varint((field << 3) | 1) + struct.pack("<d", val)


def _build_box_pb_bytes(dx: float, dy: float, dz: float) -> bytes:
    """Build a `laika_proto::Session` `.pb` with a closed `dx * dy * dz` mm box (`laika_py` or stdlib wire fallback)."""
    try:
        import numpy as _np  # noqa: F401
        from laika_py import Mesh
        from laika_py import Session

        session = Session("from_python")
        session.add_mesh(Mesh.create_box(dx, dy, dz))
        return bytes(session.pb_dumps())
    except ImportError:
        verts = (
            (0.0, 0.0, 0.0),
            (dx, 0.0, 0.0),
            (dx, dy, 0.0),
            (0.0, dy, 0.0),
            (0.0, 0.0, dz),
            (dx, 0.0, dz),
            (dx, dy, dz),
            (0.0, dy, dz),
        )
        faces = (
            (0, 3, 2, 1),
            (4, 5, 6, 7),
            (0, 1, 5, 4),
            (2, 3, 7, 6),
            (1, 2, 6, 5),
            (3, 0, 4, 7),
        )
        mesh_buf = bytearray()
        mesh_buf += _pb_ld(1, b"00000000-0000-4000-8000-000000000001")
        mesh_buf += _pb_ld(2, b"py_box")
        for idx, (x, y, z) in enumerate(verts):
            vdata = _pb_f64(1, x) + _pb_f64(2, y) + _pb_f64(3, z)
            mesh_buf += _pb_ld(3, _varint(0x08) + _varint(idx) + _pb_ld(2, vdata))
        for fidx, quad in enumerate(faces):
            fdata = _pb_ld(1, b"".join(_varint(v) for v in quad))
            mesh_buf += _pb_ld(4, _varint(0x08) + _varint(fidx) + _pb_ld(2, fdata))
        objects_buf = _pb_ld(9, bytes(mesh_buf))
        return (
            _pb_ld(1, b"from_python")
            + _pb_ld(2, b"00000000-0000-4000-8000-000000000002")
            + _pb_ld(3, objects_buf)
        )


def _assert_bytes_equal(label: str, left: bytes, right: bytes) -> None:
    if left != right:
        idx = next(
            (i for i, (a, b) in enumerate(zip(left, right)) if a != b),
            min(len(left), len(right)),
        )
        raise AssertionError(
            f"{label} diverged at byte {idx} (len {len(left)} vs {len(right)})"
        )


class TestLaikaMcpParity(unittest.TestCase):
    def test_01_mcp_rpc_initialize_tools_signatures_and_resources(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            with ViewerCliClient() as client:
                srv = create_server(client, force_builtin=True)

                init = srv.handle_rpc({"jsonrpc": "2.0", "id": 1, "method": "initialize"})
                self.assertIsNotNone(init)
                assert init is not None
                self.assertEqual(init["result"]["protocolVersion"], "2024-11-05")
                self.assertEqual(init["result"]["serverInfo"]["name"], "laika-viewer")

                tools_resp = srv.handle_rpc({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
                assert tools_resp is not None
                tool_list = tools_resp["result"]["tools"]
                self.assertGreaterEqual(len(tool_list), 124)
                names = {t["name"] for t in tool_list}
                required_tools = {
                    "solid_box",
                    "solid_block_with_hole",
                    "surface_loft",
                    "transform_move",
                    "edit_alpha",
                    "view_arctic",
                    "view_screenshot",
                    "measure_volume",
                    "file_open",
                    "file_save",
                    "file_import",
                    "file_export_obj",
                    "command_run",
                    "cli_exec",
                    "render_pb",
                    "engine_schema",
                    "stage_list_decks",
                    "stage_inspect_deck",
                    "stage_verify_decks",
                    "course_list_stages",
                    "course_get_stage",
                    "course_audit_architecture",
                    "course_verify_stages",
                    "course_render_tutorials",
                    "skills_list",
                }
                self.assertTrue(required_tools.issubset(names))

                box_fn = srv.get_tool_callable("solid_box")
                box_sig = inspect.signature(box_fn)
                self.assertEqual(list(box_sig.parameters.keys()), ["dx", "dy", "dz", "origin"])

                call_box = srv.handle_rpc(
                    {
                        "jsonrpc": "2.0",
                        "id": 3,
                        "method": "tools/call",
                        "params": {
                            "name": "solid_box",
                            "arguments": {"dx": 20, "dy": 30, "dz": 40},
                        },
                    }
                )
                assert call_box is not None
                self.assertFalse(call_box["result"]["isError"])
                created_reply = json.loads(call_box["result"]["content"][0]["text"])
                self.assertEqual(len(created_reply["created"]), 1)

                # Dotted `<area>.<thing>` is also accepted on `_BuiltinFastMCP`
                call_dotted = srv.handle_rpc(
                    {
                        "jsonrpc": "2.0",
                        "id": 4,
                        "method": "tools/call",
                        "params": {"name": "measure.volume", "arguments": {}},
                    }
                )
                assert call_dotted is not None
                self.assertFalse(call_dotted["result"]["isError"])

                res_list = srv.handle_rpc({"jsonrpc": "2.0", "id": 5, "method": "resources/list"})
                assert res_list is not None
                uris = {r["uri"] for r in res_list["result"]["resources"]}
                self.assertEqual(
                    uris,
                    {
                        "laika://document/summary",
                        "laika://ui/state",
                        "laika://commands/schema",
                        "laika://stage/decks",
                        "laika://course/stages",
                        "scene://inspect",
                        "scene://objects",
                    },
                )

                summary_rpc = srv.handle_rpc(
                    {
                        "jsonrpc": "2.0",
                        "id": 6,
                        "method": "resources/read",
                        "params": {"uri": "laika://document/summary"},
                    }
                )
                assert summary_rpc is not None
                summary = json.loads(summary_rpc["result"]["contents"][0]["text"])
                self.assertEqual(summary["object_count"], 1)

                obj_path = tmp_path / "box.obj"
                srv.invoke_tool("file_export_obj", {"path": str(obj_path)})
                self.assertTrue(obj_path.is_file())
                self.assertIn("v ", obj_path.read_text(encoding="utf-8"))

    def test_02_three_way_byte_identical_laika_and_session_parity(self) -> None:
        self.assertTrue(FLOOR_FIXTURE.is_file(), f"Missing fixture: {FLOOR_FIXTURE}")
        cli_bin = find_cli_binary()

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            for ext in ("laika", "session"):
                out_cmd = tmp_path / f"via_cmd.{ext}"
                out_op = tmp_path / f"via_op.{ext}"
                out_mcp = tmp_path / f"via_mcp.{ext}"

                subprocess.run(
                    [
                        str(cli_bin),
                        "exec",
                        str(FLOOR_FIXTURE),
                        "--cmd",
                        "Select All",
                        "--cmd",
                        "Move 120,40,-15",
                        "--cmd",
                        "Object Alpha 0.75",
                        "--cmd",
                        "Arctic On",
                        "--cmd",
                        "View Isometric",
                        "--save",
                        str(out_cmd),
                    ],
                    check=True,
                    capture_output=True,
                    text=True,
                )

                subprocess.run(
                    [
                        str(cli_bin),
                        "exec",
                        str(FLOOR_FIXTURE),
                        "--op",
                        json.dumps({"op": "select.all"}),
                        "--op",
                        json.dumps({"op": "transform.move", "delta": [120.0, 40.0, -15.0]}),
                        "--op",
                        json.dumps({"op": "edit.alpha", "alpha": 0.75}),
                        "--op",
                        json.dumps({"op": "view.arctic", "enabled": True}),
                        "--op",
                        json.dumps({"op": "view.standard", "preset": "iso"}),
                        "--save",
                        str(out_op),
                    ],
                    check=True,
                    capture_output=True,
                    text=True,
                )

                with ViewerCliClient(binary=cli_bin, open_path=FLOOR_FIXTURE) as client:
                    srv = create_server(client, force_builtin=True)
                    srv.invoke_tool("select_all", {})
                    srv.invoke_tool("transform_move", {"delta": [120.0, 40.0, -15.0]})
                    srv.invoke_tool("edit_alpha", {"alpha": 0.75})
                    srv.invoke_tool("view_arctic", {"enabled": True})
                    srv.invoke_tool("view_standard", {"preset": "iso"})
                    srv.invoke_tool("file_save", {"path": str(out_mcp)})

                bytes_cmd = out_cmd.read_bytes()
                bytes_op = out_op.read_bytes()
                bytes_mcp = out_mcp.read_bytes()
                self.assertGreater(len(bytes_cmd), 1_000)
                _assert_bytes_equal(f".{ext} --cmd vs --op", bytes_cmd, bytes_op)
                _assert_bytes_equal(f".{ext} --cmd vs FastMCP", bytes_cmd, bytes_mcp)

    def test_03_pb_import_and_exact_volume_measurement(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            pb_path = pathlib.Path(tmp) / "box_50_60_70.pb"
            pb_path.write_bytes(_build_box_pb_bytes(50.0, 60.0, 70.0))

            with ViewerCliClient() as client:
                srv = create_server(client, force_builtin=True)
                imp = srv.invoke_tool("file_import", {"path": str(pb_path)})
                self.assertEqual(len(imp["created"]), 1)

                vol = srv.invoke_tool("measure_volume", {})
                self.assertAlmostEqual(vol["data"]["volume_mm3"], 210_000.0, delta=1.0)
                self.assertAlmostEqual(vol["data"]["volume_m3"], 0.00021, delta=1.0e-9)

    def test_04_offline_stage_decks_course_stages_and_mirrored_skills(self) -> None:
        srv_offline = create_server(ViewerCliClient(auto_start=False), force_builtin=True)

        decks = srv_offline.invoke_tool("stage_list_decks", {})
        self.assertEqual(decks["count"], 14)
        self.assertEqual(len(decks["decks"]), 14)
        decks_stdlib = list_stage_decks(force_stdlib=True)
        self.assertEqual(decks_stdlib["count"], 14)
        for dy, ds in zip(decks["decks"], decks_stdlib["decks"]):
            self.assertEqual(
                (dy["slug"], dy["chapter_count"], dy["slide_count"], dy["step_count"]),
                (ds["slug"], ds["chapter_count"], ds["slide_count"], ds["step_count"]),
            )

        fd_deck = srv_offline.invoke_tool("stage_inspect_deck", {"deck": "force-density"})
        self.assertEqual(fd_deck["chapter_count"], 5)
        self.assertGreater(fd_deck["step_count"], 10)
        verified = srv_offline.invoke_tool("stage_verify_decks", {"offline_only": True})
        self.assertTrue(verified["ok"])
        self.assertEqual(verified["deck_count"], 14)

        stages = srv_offline.invoke_tool("course_list_stages", {})
        self.assertEqual(stages["count"], 13)
        self.assertEqual(stages["stages"][0]["slug"], "01-model")
        self.assertEqual(stages["stages"][-1]["slug"], "13-web-stage-complete")
        stage_eight = srv_offline.invoke_tool("course_get_stage", {"stage": "08-commands"})
        self.assertEqual(stage_eight["layer"], "L5")

        skills = srv_offline.invoke_tool("skills_list", {})
        self.assertGreaterEqual(skills["count"], 20)
        skill_names = {s["folder"] for s in skills["skills"]}
        self.assertTrue(
            {"laika_viewer", "laika_viewer_stages", "laika_viewer_extend", "laika_viewer_mcp"}.issubset(
                skill_names
            )
        )
        self.assertTrue(skills["mirrored_all"], f"Unmirrored skills: {skills}")

        claude_skills = LAIKA_ROOT / ".claude" / "skills"
        agents_skills = LAIKA_ROOT / ".agents" / "skills"
        self.assertTrue(claude_skills.is_dir())
        self.assertTrue(agents_skills.is_dir())
        claude_files = sorted(p.relative_to(claude_skills) for p in claude_skills.rglob("*") if p.is_file())
        agents_files = sorted(p.relative_to(agents_skills) for p in agents_skills.rglob("*") if p.is_file())
        self.assertEqual(claude_files, agents_files)
        for rel in claude_files:
            cf = claude_skills / rel
            af = agents_skills / rel
            self.assertFalse(cf.is_symlink(), f"Symlink forbidden: {cf}")
            self.assertFalse(af.is_symlink(), f"Symlink forbidden: {af}")
            self.assertEqual(cf.read_bytes(), af.read_bytes(), f"Skill drift in {rel}")

    def test_05_png_and_ppm_view_screenshot_magic_bytes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            png_path = tmp_path / "shot.png"
            ppm_path = tmp_path / "shot.ppm"
            with ViewerCliClient() as client:
                srv = create_server(client, force_builtin=True)
                srv.invoke_tool("solid_box", {"dx": 120, "dy": 160, "dz": 200})
                srv.invoke_tool("view_fit", {})
                srv.invoke_tool(
                    "view_screenshot",
                    {"path": str(png_path), "width": 320, "height": 200},
                )
                srv.invoke_tool(
                    "view_screenshot",
                    {"path": str(ppm_path), "width": 320, "height": 200},
                )

            png_bytes = png_path.read_bytes()
            ppm_bytes = ppm_path.read_bytes()
            self.assertTrue(png_bytes.startswith(b"\x89PNG\r\n\x1a\n"))
            self.assertTrue(ppm_bytes.startswith(b"P6\n320 200\n255\n"))


if __name__ == "__main__":
    unittest.main()
