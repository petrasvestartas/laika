"""Model Context Protocol (FastMCP + stdlib JSON-RPC 2.0) server and client for Laika Viewer."""

from __future__ import annotations

from .client import ViewerCliClient
from .client import ViewerOpError
from .client import find_cli_binary
from .client import normalize_command_id
from .server import create_server
from .server import main

__all__ = [
    "ViewerCliClient",
    "ViewerOpError",
    "create_server",
    "find_cli_binary",
    "main",
    "normalize_command_id",
]
