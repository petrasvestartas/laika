"""Persistent JSON-RPC 2.0 MCP stdio client for `laika-viewer-cli mcp`."""

from __future__ import annotations

import json
import os
import pathlib
import subprocess
from typing import Any

_TARGET_TRIPLES: tuple[str, ...] = (
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "",
)
_PROFILES: tuple[str, ...] = ("release", "debug")
_BIN_NAMES: tuple[str, ...] = ("laika-viewer-cli", "laika-viewer-cli.exe")


class ViewerOpError(RuntimeError):
    """Structured error raised when an MCP tool call, JSON-RPC request, or CLI subcommand fails."""

    def __init__(self, code: str | int, message: str) -> None:
        self.code = str(code)
        self.op_message = message
        super().__init__(f"[{self.code}] {message}")


def _laika_root() -> pathlib.Path:
    return pathlib.Path(__file__).resolve().parents[3]


def normalize_command_id(tool_name: str, known_map: dict[str, str] | None = None) -> str:
    """Normalize `<area>_<thing>` or `<area>.<thing>` into canonical dotted `<area>.<thing>`."""
    cleaned = tool_name.strip()
    if known_map and cleaned in known_map:
        return known_map[cleaned]
    if "." in cleaned:
        return cleaned
    if "_" in cleaned:
        return cleaned.replace("_", ".", 1)
    return cleaned


def find_cli_binary() -> pathlib.Path:
    """Locate `laika-viewer-cli` via `LAIKA_VIEWER_CLI`, `CARGO_TARGET_DIR`, or `laika_viewer/target`."""
    env_bin = os.environ.get("LAIKA_VIEWER_CLI")
    if env_bin:
        explicit = pathlib.Path(env_bin)
        if explicit.is_file():
            return explicit
        raise FileNotFoundError(f"LAIKA_VIEWER_CLI={env_bin!r} does not exist")

    target_roots: list[pathlib.Path] = []
    cargo_target = os.environ.get("CARGO_TARGET_DIR")
    if cargo_target:
        target_roots.append(pathlib.Path(cargo_target))
    viewer_target = _laika_root() / "laika_viewer" / "target"
    if viewer_target not in target_roots:
        target_roots.append(viewer_target)

    found: list[pathlib.Path] = []
    seen: set[pathlib.Path] = set()
    for root in target_roots:
        for triple in _TARGET_TRIPLES:
            base = root / triple if triple else root
            for profile in _PROFILES:
                for bname in _BIN_NAMES:
                    candidate = base / profile / bname
                    if candidate.is_file():
                        resolved = candidate.resolve()
                        if resolved not in seen:
                            seen.add(resolved)
                            found.append(candidate)

    if found:
        return max(found, key=lambda p: p.stat().st_mtime)

    raise FileNotFoundError(
        "laika-viewer-cli binary not found; build it with "
        "`cargo build --manifest-path laika_viewer/Cargo.toml "
        "--target x86_64-unknown-linux-gnu -p laika-viewer-cli`"
    )


class ViewerCliClient:
    """Spawns `laika-viewer-cli mcp` over line-buffered stdio speaking JSON-RPC 2.0 (`2024-11-05`)."""

    def __init__(
        self,
        binary: str | os.PathLike[str] | None = None,
        open_path: str | os.PathLike[str] | None = None,
        *,
        auto_start: bool = True,
    ) -> None:
        self._binary_arg = pathlib.Path(binary) if binary is not None else None
        self._open_path = pathlib.Path(open_path) if open_path is not None else None
        self._binary: pathlib.Path | None = self._binary_arg
        self._proc: subprocess.Popen[str] | None = None
        self._seq = 0
        self._known_snake_to_dotted: dict[str, str] = {}
        self.server_info: dict[str, Any] = {}
        if auto_start:
            self._ensure_started()

    @property
    def binary(self) -> pathlib.Path:
        if self._binary is None:
            self._binary = find_cli_binary()
        return self._binary

    @property
    def is_running(self) -> bool:
        return self._proc is not None and self._proc.poll() is None

    def _ensure_started(self) -> None:
        if self.is_running:
            return
        cmd = [str(self.binary), "mcp"]
        if self._open_path is not None:
            cmd.extend(["--open", str(self._open_path)])
        self._proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        self.initialize()

    def rpc(self, method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
        """Send one JSON-RPC 2.0 request and return its `result` object (or raise `ViewerOpError`)."""
        self._ensure_started()
        if self._proc is None or self._proc.poll() is not None or self._proc.stdin is None or self._proc.stdout is None:
            stderr = self._proc.stderr.read() if (self._proc and self._proc.stderr) else ""
            raise RuntimeError(f"laika-viewer-cli mcp exited unexpectedly: {stderr.strip()}")

        self._seq += 1
        req: dict[str, Any] = {
            "jsonrpc": "2.0",
            "id": self._seq,
            "method": method,
            "params": params if params is not None else {},
        }
        self._proc.stdin.write(json.dumps(req, separators=(",", ":")) + "\n")
        self._proc.stdin.flush()

        raw = self._proc.stdout.readline()
        if not raw:
            stderr = self._proc.stderr.read() if self._proc.stderr else ""
            raise RuntimeError(f"EOF from laika-viewer-cli mcp: {stderr.strip()}")

        resp = json.loads(raw)
        err = resp.get("error")
        if err is not None:
            if isinstance(err, dict):
                raise ViewerOpError(err.get("code", "rpc_error"), err.get("message", "JSON-RPC error"))
            raise ViewerOpError("rpc_error", str(err))
        result = resp.get("result")
        return result if isinstance(result, dict) else {"value": result}

    def initialize(self) -> dict[str, Any]:
        """Perform standard MCP `2024-11-05` `initialize` handshake."""
        result = self.rpc(
            "initialize",
            {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "laika-mcp", "version": "0.1.0"},
            },
        )
        self.server_info = result.get("serverInfo", {})
        return result

    def list_tools(self) -> list[dict[str, Any]]:
        """Return the tool descriptors advertised by `laika-viewer-cli mcp` (`tools/list`)."""
        tools = self.rpc("tools/list").get("tools", [])
        for spec in tools:
            name = spec.get("name")
            if isinstance(name, str) and "." in name:
                self._known_snake_to_dotted[name.replace(".", "_")] = name
        return list(tools)

    def execute(self, tool_name: str, **fields: Any) -> dict[str, Any]:
        """Execute a viewer command via MCP `tools/call`, normalizing `<area>_<thing>` or `<area>.<thing>`."""
        dotted = normalize_command_id(tool_name, self._known_snake_to_dotted)
        arguments = {k: v for k, v in fields.items() if v is not None}
        res = self.rpc("tools/call", {"name": dotted, "arguments": arguments})
        content = res.get("content") or []
        first_text = content[0].get("text", "") if content and isinstance(content[0], dict) else ""

        if res.get("isError", False):
            try:
                parsed_err = json.loads(first_text) if first_text else None
            except ValueError:
                parsed_err = None
            if isinstance(parsed_err, dict) and "message" in parsed_err:
                raise ViewerOpError(parsed_err.get("code", "command_error"), str(parsed_err["message"]))
            if ": " in first_text:
                code_prefix, msg_rest = first_text.split(": ", 1)
                if code_prefix.isidentifier():
                    raise ViewerOpError(code_prefix, msg_rest)
            raise ViewerOpError("command_error", first_text or f"command `{dotted}` failed")

        if not first_text:
            return {}
        try:
            decoded = json.loads(first_text)
        except ValueError:
            return {"text": first_text}
        return decoded if isinstance(decoded, dict) else {"value": decoded}

    def read_resource(self, uri: str = "laika://document/summary") -> dict[str, Any]:
        """Read a JSON MCP resource (`laika://document/summary` or `laika://ui/state`)."""
        res = self.rpc("resources/read", {"uri": uri})
        contents = res.get("contents") or []
        if not contents or not isinstance(contents[0], dict):
            return {}
        raw_text = contents[0].get("text", "")
        if not raw_text:
            return {}
        decoded = json.loads(raw_text)
        return decoded if isinstance(decoded, dict) else {"value": decoded}

    def run_subcommand(
        self,
        *args: str,
        env: dict[str, str] | None = None,
        check: bool = True,
    ) -> subprocess.CompletedProcess[str]:
        """Run a batch `laika-viewer-cli` subcommand (`exec`, `render-pb`, `schema`, `verify-stages`, ...)."""
        merged_env = os.environ.copy()
        if env:
            merged_env.update(env)
        proc = subprocess.run(
            [str(self.binary), *(str(a) for a in args)],
            env=merged_env,
            capture_output=True,
            text=True,
            check=False,
        )
        if check and proc.returncode != 0:
            detail = (proc.stderr or proc.stdout or f"exit status {proc.returncode}").strip()
            raise ViewerOpError("cli_error", detail)
        return proc

    def close(self) -> None:
        if self._proc is not None:
            if self._proc.poll() is None:
                if self._proc.stdin:
                    try:
                        self._proc.stdin.close()
                    except OSError:
                        pass
                try:
                    self._proc.wait(timeout=3.0)
                except subprocess.TimeoutExpired:
                    self._proc.kill()
                    self._proc.wait(timeout=3.0)
            for stream in (self._proc.stdin, self._proc.stdout, self._proc.stderr):
                if stream is not None:
                    try:
                        stream.close()
                    except OSError:
                        pass
        self._proc = None

    def __enter__(self) -> ViewerCliClient:
        return self

    def __exit__(self, *_exc: object) -> None:
        self.close()
