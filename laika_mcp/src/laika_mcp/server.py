"""FastMCP and zero-dependency JSON-RPC 2.0 MCP server for Laika Viewer."""

from __future__ import annotations

from collections.abc import Callable
import inspect
import json
import pathlib
import sys
from typing import Any

from .catalog import audit_viewer_architecture
from .catalog import get_course_stage
from .catalog import inspect_stage_deck
from .catalog import list_course_stages
from .catalog import list_repo_skills
from .catalog import list_stage_decks
from .catalog import static_engine_tools
from .catalog import verify_stage_decks
from .client import ViewerCliClient
from .client import ViewerOpError
from .client import find_cli_binary

try:
    from fastmcp import FastMCP as _UpstreamFastMCP  # type: ignore[import-not-found]
except ImportError:
    try:
        from mcp.server.fastmcp import FastMCP as _UpstreamFastMCP  # type: ignore[import-not-found]
    except ImportError:
        _UpstreamFastMCP = None


def _json_type(annotation: Any) -> str:
    text = str(annotation)
    if "bool" in text:
        return "boolean"
    if "int" in text and "float" not in text:
        return "integer"
    if "float" in text:
        return "number"
    if "list" in text:
        return "array"
    if "dict" in text:
        return "object"
    return "string"


def _py_annotation_for_schema(prop_name: str, prop_schema: dict[str, Any], required: bool) -> Any:
    jtype = prop_schema.get("type", "string")
    if prop_name in ("alpha", "strength"):
        base: Any = float | str
    elif jtype == "boolean":
        base = bool
    elif jtype == "integer":
        base = int
    elif jtype == "number":
        base = float
    elif jtype == "array":
        base = list[Any]
    elif jtype == "object":
        base = dict[str, Any]
    else:
        base = str
    return base if required else (base | None)


class _BuiltinFastMCP:
    """Zero-dependency MCP JSON-RPC 2.0 (`2024-11-05`) stdio server matching FastMCP's decorator API."""

    def __init__(self, name: str) -> None:
        self.name = name
        self._tools: dict[str, tuple[Callable[..., Any], dict[str, Any]]] = {}
        self._aliases: dict[str, str] = {}
        self._resources: dict[str, Callable[[], str]] = {}

    def tool(
        self,
        name: str | None = None,
        *,
        description: str | None = None,
        input_schema: dict[str, Any] | None = None,
        aliases: list[str] | None = None,
    ) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
        def decorator(fn: Callable[..., Any]) -> Callable[..., Any]:
            tool_name = name or fn.__name__
            doc_text = (description if description is not None else (inspect.getdoc(fn) or "")).strip()
            if input_schema is not None:
                schema_body = input_schema
            else:
                sig = inspect.signature(fn)
                props: dict[str, Any] = {}
                required: list[str] = []
                for param_name, param in sig.parameters.items():
                    if param.kind in (inspect.Parameter.VAR_POSITIONAL, inspect.Parameter.VAR_KEYWORD):
                        continue
                    props[param_name] = {"type": _json_type(param.annotation)}
                    if param.default is inspect.Parameter.empty:
                        required.append(param_name)
                schema_body = {
                    "type": "object",
                    "properties": props,
                    "required": required,
                }
            descriptor = {
                "name": tool_name,
                "description": doc_text,
                "inputSchema": schema_body,
            }
            self._tools[tool_name] = (fn, descriptor)
            for alias in aliases or []:
                self._aliases[alias] = tool_name
            return fn

        return decorator

    def resource(self, uri: str) -> Callable[[Callable[[], str]], Callable[[], str]]:
        def decorator(fn: Callable[[], str]) -> Callable[[], str]:
            self._resources[uri] = fn
            return fn

        return decorator

    def get_tool_callable(self, name: str) -> Callable[..., Any]:
        resolved = self._resolve_tool_name(name)
        return self._tools[resolved][0]

    def _resolve_tool_name(self, name: str) -> str:
        if name in self._tools:
            return name
        if name in self._aliases:
            return self._aliases[name]
        underscored = name.replace(".", "_")
        if underscored in self._tools:
            return underscored
        raise KeyError(f"unknown tool: {name}")

    def list_tool_schemas(self) -> list[dict[str, Any]]:
        return [schema for _, schema in self._tools.values()]

    def list_resource_uris(self) -> list[str]:
        return list(self._resources.keys())

    def invoke_tool(self, name: str, arguments: dict[str, Any] | None = None) -> dict[str, Any]:
        resolved = self._resolve_tool_name(name)
        fn, _ = self._tools[resolved]
        return fn(**(arguments or {}))

    def invoke_resource(self, uri: str) -> str:
        if uri not in self._resources:
            raise ViewerOpError(-32602, f"unknown resource uri `{uri}`")
        return self._resources[uri]()

    def handle_rpc(self, msg: dict[str, Any]) -> dict[str, Any] | None:
        method = str(msg.get("method") or "")
        req_id = msg.get("id")
        params = msg.get("params") or {}
        if req_id is None or method.startswith("notifications/"):
            return None
        try:
            if method == "initialize":
                result: Any = {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {"tools": {}, "resources": {}},
                    "serverInfo": {"name": self.name, "version": "0.1.0"},
                }
            elif method == "ping":
                result = {}
            elif method == "tools/list":
                result = {"tools": self.list_tool_schemas()}
            elif method == "tools/call":
                tname = str(params.get("name") or "")
                targs = params.get("arguments") or {}
                try:
                    out = self.invoke_tool(tname, targs)
                    result = {
                        "content": [{"type": "text", "text": json.dumps(out)}],
                        "isError": False,
                    }
                except ViewerOpError as err:
                    result = {
                        "content": [
                            {
                                "type": "text",
                                "text": json.dumps({"code": err.code, "message": err.op_message}),
                            }
                        ],
                        "isError": True,
                    }
            elif method == "resources/list":
                result = {
                    "resources": [
                        {"uri": uri, "name": uri, "mimeType": "application/json"}
                        for uri in self.list_resource_uris()
                    ]
                }
            elif method == "resources/read":
                uri = str(params.get("uri") or "")
                text = self.invoke_resource(uri)
                result = {
                    "contents": [{"uri": uri, "mimeType": "application/json", "text": text}]
                }
            else:
                return {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": {"code": -32601, "message": f"method not found: {method}"},
                }
            return {"jsonrpc": "2.0", "id": req_id, "result": result}
        except ViewerOpError as err:
            code_num = int(err.code) if err.code.lstrip("-").isdigit() else -32602
            return {
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {"code": code_num, "message": err.op_message},
            }
        except Exception as exc:  # noqa: BLE001
            return {
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {"code": -32603, "message": str(exc)},
            }

    def run(self) -> None:
        for line in sys.stdin:
            stripped = line.strip()
            if not stripped:
                continue
            try:
                parsed = json.loads(stripped)
            except ValueError as err:
                sys.stdout.write(
                    json.dumps(
                        {
                            "jsonrpc": "2.0",
                            "id": None,
                            "error": {"code": -32700, "message": f"parse error: {err}"},
                        }
                    )
                    + "\n"
                )
                sys.stdout.flush()
                continue
            resp = self.handle_rpc(parsed)
            if resp is not None:
                sys.stdout.write(json.dumps(resp) + "\n")
                sys.stdout.flush()


def _make_engine_tool_fn(
    own_client: ViewerCliClient,
    dotted_id: str,
    py_name: str,
    description: str,
    input_schema: dict[str, Any],
) -> Callable[..., dict[str, Any]]:
    props = input_schema.get("properties") or {}
    req_set = set(input_schema.get("required") or [])

    ordered_names = [k for k in props if k in req_set] + [k for k in props if k not in req_set]
    sig_params: list[inspect.Parameter] = []
    annotations: dict[str, Any] = {}

    for pname in ordered_names:
        pschema = props[pname] if isinstance(props[pname], dict) else {}
        is_req = pname in req_set
        ann = _py_annotation_for_schema(pname, pschema, is_req)
        annotations[pname] = ann
        sig_params.append(
            inspect.Parameter(
                pname,
                kind=inspect.Parameter.POSITIONAL_OR_KEYWORD,
                default=inspect.Parameter.empty if is_req else None,
                annotation=ann,
            )
        )
    annotations["return"] = dict[str, Any]

    def _engine_tool(**kwargs: Any) -> dict[str, Any]:
        return own_client.execute(dotted_id, **kwargs)

    _engine_tool.__name__ = py_name
    _engine_tool.__qualname__ = py_name
    _engine_tool.__doc__ = description
    _engine_tool.__annotations__ = annotations
    _engine_tool.__signature__ = inspect.Signature(  # type: ignore[attr-defined]
        parameters=sig_params,
        return_annotation=dict[str, Any],
    )
    return _engine_tool


def _merge_engine_specs(live_tools: list[dict[str, Any]] | None) -> list[dict[str, Any]]:
    fallback = static_engine_tools()
    if not live_tools:
        return fallback
    by_name: dict[str, dict[str, Any]] = {}
    ordered: list[dict[str, Any]] = []
    for item in live_tools:
        raw_name = str(item.get("name") or "")
        if not raw_name:
            continue
        by_name[raw_name] = item
        ordered.append(item)
    for fb in fallback:
        fb_name = fb["name"]
        if fb_name not in by_name and fb_name.replace(".", "_") not in by_name:
            ordered.append(fb)
    return ordered


def create_server(client: ViewerCliClient | None = None, *, force_builtin: bool = False) -> Any:
    """Create the `laika-viewer` MCP server exposing all 4 tool families and 7 resources."""
    own_client = client if client is not None else ViewerCliClient(auto_start=False)
    is_builtin = force_builtin or _UpstreamFastMCP is None
    mcp: Any = _BuiltinFastMCP("laika-viewer") if is_builtin else _UpstreamFastMCP("laika-viewer")
    mcp.viewer_client = own_client

    live_tools = own_client.list_tools() if own_client.is_running else None
    engine_specs = _merge_engine_specs(live_tools)

    # Family 1 — All 114 CAD Engine Commands (`<area>_<thing>`) + `command_run`
    for spec in engine_specs:
        raw_id = str(spec["name"])
        dotted_id = raw_id if "." in raw_id else raw_id.replace("_", ".", 1)
        py_name = dotted_id.replace(".", "_")
        desc = str(spec.get("description") or dotted_id)
        in_schema = spec.get("inputSchema") or {"type": "object", "properties": {}, "required": []}
        own_client._known_snake_to_dotted[py_name] = dotted_id
        fn = _make_engine_tool_fn(own_client, dotted_id, py_name, desc, in_schema)
        if isinstance(mcp, _BuiltinFastMCP):
            mcp.tool(
                name=py_name,
                description=desc,
                input_schema=in_schema,
                aliases=[dotted_id],
            )(fn)
        else:
            mcp.tool(name=py_name, description=desc)(fn)

    # Family 2 — Headless CLI, Render & Schema Tools
    @mcp.tool()
    def cli_exec(
        cmds: list[str] | None = None,
        ops: list[Any] | None = None,
        open_path: str | None = None,
        save_path: str | None = None,
        export_obj_path: str | None = None,
        render_path: str | None = None,
        width: int | None = None,
        height: int | None = None,
    ) -> dict[str, Any]:
        """Run headless batch `laika-viewer-cli exec` with `--cmd`, `--op`, `--save`, `--export-obj`, and `--render`."""
        argv: list[str] = ["exec"]
        if open_path:
            argv.extend(["--open", open_path])
        for cmd_line in cmds or []:
            argv.extend(["--cmd", cmd_line])
        for op_item in ops or []:
            encoded = op_item if isinstance(op_item, str) else json.dumps(op_item, separators=(",", ":"))
            argv.extend(["--op", encoded])
        if save_path:
            argv.extend(["--save", save_path])
        if export_obj_path:
            argv.extend(["--export-obj", export_obj_path])
        if render_path:
            argv.extend(["--render", render_path])
        if width is not None:
            argv.extend(["--width", str(width)])
        if height is not None:
            argv.extend(["--height", str(height)])
        proc = own_client.run_subcommand(*argv)
        outputs = [json.loads(ln) for ln in proc.stdout.splitlines() if ln.strip()]
        return {
            "ok": True,
            "outputs": outputs,
            "save_path": save_path,
            "export_obj_path": export_obj_path,
            "render_path": render_path,
        }

    @mcp.tool()
    def render_pb(
        pb_path: str,
        out_path: str,
        width: int = 1920,
        height: int = 1280,
        view: str = "iso",
        arctic: bool = False,
        outlines: bool | None = None,
        opacity: float = 1.0,
        no_grid: bool = False,
        perspective: bool = False,
        lit: bool | None = None,
        edl: float | None = None,
        ground_shadow: bool = True,
        target_mm: list[float] | None = None,
    ) -> dict[str, Any]:
        """Render a `laika_proto` `.pb` file headlessly to `.png` or `.ppm` via `laika-viewer-cli render-pb`."""
        env: dict[str, str] = {
            "VIEWER_W": str(width),
            "VIEWER_H": str(height),
            "VIEWER_VIEW": view,
            "VIEWER_ARCTIC": "1" if arctic else "0",
            "VIEWER_OPACITY": str(opacity),
            "VIEWER_NO_GRID": "1" if no_grid else "0",
            "VIEWER_PERSP": "1" if perspective else "0",
            "VIEWER_GROUND": "1" if ground_shadow else "0",
        }
        if outlines is not None:
            env["VIEWER_OUTLINES"] = "1" if outlines else "0"
        if lit is not None:
            env["VIEWER_LIT"] = "1" if lit else "0"
        if edl is not None:
            env["VIEWER_EDL"] = str(edl)
        if target_mm is not None and len(target_mm) == 3:
            env["VIEWER_TARGET"] = f"{target_mm[0]},{target_mm[1]},{target_mm[2]}"
        own_client.run_subcommand("render-pb", out_path, pb_path, env=env)
        out_file = pathlib.Path(out_path)
        return {
            "ok": True,
            "pb_path": pb_path,
            "out_path": out_path,
            "width": width,
            "height": height,
            "bytes": out_file.stat().st_size if out_file.is_file() else 0,
        }

    @mcp.tool()
    def engine_schema(area: str | None = None) -> dict[str, Any]:
        """Return JSON Schemas for all Laika Viewer engine commands, optionally filtered by `<area>`."""
        prefix = f"{area.strip().lower().rstrip('.')}." if area else None
        commands: list[dict[str, Any]] = []
        areas_seen: set[str] = set()
        for spec in engine_specs:
            cid = str(spec["name"])
            dotted = cid if "." in cid else cid.replace("_", ".", 1)
            cmd_area = dotted.split(".", 1)[0]
            areas_seen.add(cmd_area)
            if prefix and not dotted.startswith(prefix):
                continue
            commands.append(
                {
                    "id": dotted,
                    "tool": dotted.replace(".", "_"),
                    "description": spec.get("description", ""),
                    "schema": spec.get("inputSchema", {}),
                }
            )
        return {
            "count": len(commands),
            "areas": sorted(areas_seen),
            "commands": commands,
        }

    # Family 3 — Stage Mathematical Presentation Tools
    @mcp.tool()
    def stage_list_decks() -> dict[str, Any]:
        """List all 14 YAML mathematical presentation decks in `laika_viewer/examples/stage/`."""
        return list_stage_decks()

    @mcp.tool()
    def stage_inspect_deck(deck: str, chapter: str | None = None) -> dict[str, Any]:
        """Inspect a Stage presentation deck (`index.yaml`, chapters, slides, steps, nets, and blocks)."""
        return inspect_stage_deck(deck, chapter)

    @mcp.tool()
    def stage_verify_decks(
        test_filter: str = "decks_rest_cleanly_at_every_step",
        offline_only: bool = False,
    ) -> dict[str, Any]:
        """Verify all Stage YAML decks statically and run `laika-viewer-stage` layout/overlap tests."""
        return verify_stage_decks(test_filter=test_filter, offline_only=offline_only)

    # Family 4 — 13-Stage Course, End-User API & Architecture Audit Tools
    @mcp.tool()
    def course_list_stages() -> dict[str, Any]:
        """List all 13 cumulative Laika Viewer stages (`01-model` .. `13-web-stage-complete`) and `L0..L6` crates."""
        return list_course_stages()

    @mcp.tool()
    def course_get_stage(stage: str) -> dict[str, Any]:
        """Inspect one of the 13 viewer stages (`1..13` or slug) with owned `--8<--` steps and verification commands."""
        return get_course_stage(stage)

    @mcp.tool()
    def course_audit_architecture(max_file_lines: int = 280) -> dict[str, Any]:
        """Audit `laika_viewer` against the `<= 280`-line cap, `1 Step = 1 File` `--8<--` parity, and `L0..L6` DAG."""
        return audit_viewer_architecture(max_file_lines=max_file_lines)

    @mcp.tool()
    def course_verify_stages() -> dict[str, Any]:
        """Compile, clippy-check, test, and `wasm32`-verify all 13 isolated stages via `laika-viewer-cli verify-stages`."""
        proc = own_client.run_subcommand("verify-stages")
        return {"ok": True, "stdout": proc.stdout.strip()}

    @mcp.tool()
    def course_render_tutorials(out_dir: str = "target/tutorials") -> dict[str, Any]:
        """Render the tutorial figure gallery headlessly via `laika-viewer-cli render-tutorials`."""
        proc = own_client.run_subcommand("render-tutorials", out_dir)
        return {"ok": True, "out_dir": out_dir, "stdout": proc.stdout.strip()}

    @mcp.tool()
    def skills_list() -> dict[str, Any]:
        """List all available `.claude/skills` and `.agents/skills` runbooks and verify mirror parity."""
        return list_repo_skills()

    # 7 MCP Resources
    @mcp.resource("laika://document/summary")
    def resource_document_summary() -> str:
        return json.dumps(own_client.read_resource("laika://document/summary"))

    @mcp.resource("laika://ui/state")
    def resource_ui_state() -> str:
        return json.dumps(own_client.read_resource("laika://ui/state"))

    @mcp.resource("laika://commands/schema")
    def resource_commands_schema() -> str:
        return json.dumps(engine_schema())

    @mcp.resource("laika://stage/decks")
    def resource_stage_decks() -> str:
        return json.dumps(list_stage_decks())

    @mcp.resource("laika://course/stages")
    def resource_course_stages() -> str:
        return json.dumps(list_course_stages())

    @mcp.resource("scene://inspect")
    def resource_scene_inspect() -> str:
        return json.dumps(own_client.read_resource("laika://document/summary"))

    @mcp.resource("scene://objects")
    def resource_scene_objects() -> str:
        summary = own_client.read_resource("laika://document/summary")
        return json.dumps(summary.get("objects", []))

    return mcp


def main() -> None:
    """Run the `laika-viewer` MCP server over stdio."""
    client = ViewerCliClient(auto_start=False)
    try:
        try:
            find_cli_binary()
            client._ensure_started()
        except FileNotFoundError:
            pass
        server = create_server(client)
        server.run()
    finally:
        client.close()


if __name__ == "__main__":
    main()
