"""Verify that each Vulkan reference requests the isolated launcher."""
from unittest.mock import patch

import canvas_runner
import inspect_fingerprint
import mesh_3d_fingerprint


def check_renderers(work):
    class ReachedRenderer(Exception):
        pass

    for module, render, args in (
        (canvas_runner, canvas_runner.capture, ()),
        (mesh_3d_fingerprint, mesh_3d_fingerprint.reference, ([],)),
        (inspect_fingerprint, inspect_fingerprint.reference, ()),
    ):
        with patch.object(module, "run", side_effect=ReachedRenderer) as launch:
            try:
                render("test-renderer", work, 0, *args)
            except ReachedRenderer:
                pass
            launch.assert_called_once()
            command = launch.call_args.args[0]
            if command[0] != "test-renderer" or "vulkan" not in command or not launch.call_args.kwargs.get("offscreen"):
                raise ValueError(f"{module.__name__} did not request an isolated Vulkan render")
