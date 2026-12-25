# Astral City

The game benchmark for Astral Windows Tool: one rainy night street with a shootout, drawn with real ray tracing on cards that support it. Everything (shapes, materials, signs) is made by code when it starts.

- `astral-city` runs the full test in fullscreen: 3 runs of 24 seconds, no FPS cap. Result: average, 1% low and 0.1% low (median of the runs).
- `--json result.json` saves the result. `--window`, `--size 3840x2160`, `--materials 8192`, `--no-ray-tracing`, `--api dx12|vulkan`, `--passes`, `--seconds`.
- `--shot 5.6 --out picture` draws a picture instead. It works without a graphics card (Mesa llvmpipe on Linux, WARP on Windows).

`stats::compare` decides if a difference is certain: at least 3 runs on each side, no overlap between them, and at least 1 %.

Limits: results only compare with the same version, resolution, materials and ray tracing setting. It is not the FPS you get in another game.
