# Astral City

The game benchmark for Astral Windows Tool: one rainy night street with a shootout, drawn with real ray tracing on cards that support it. The people, the car, the house fronts and most materials are free models, see `CREDITS.md`. `tools/fetch.sh` downloads them and `tools/pack.py` (Blender as a Python module) builds `city.pack`, which must lie next to the program. It is about 200 MB and is not in the repository; the CI job "Game models" builds it.

- `astral-city` runs the full test in fullscreen: 3 runs of 24 seconds, no FPS cap. Result: average, 1% low and 0.1% low (median of the runs).
- `--json result.json` saves the result. `--window`, `--size 3840x2160`, `--materials 8192`, `--no-ray-tracing`, `--api dx12|vulkan`, `--passes`, `--seconds`.
- `--rays 4` uses more rays per pixel. `--extreme` is 4K, 8K materials and 4 rays; it needs a graphics card with a lot of memory.
- Pack pictures are 2K at most. The 8K materials are the ones painted by code (road, paving and metal detail).
- `--shot 5.6 --out picture` draws a picture instead. It works without a graphics card (Mesa llvmpipe on Linux, WARP on Windows).

`stats::compare` decides if a difference is certain: at least 3 runs on each side, no overlap between them, and at least 1 %.

Limits: results only compare with the same version, resolution, materials and ray tracing setting. It is not the FPS you get in another game.
