# Astral City

The game benchmark for Astral Windows Tool: one rainy night street with a shootout, drawn with real ray tracing on cards that support it. The people, the car, the house fronts and most materials are free models, see `CREDITS.md`. `tools/fetch.sh` downloads them and `tools/pack.py` (Blender as a Python module) builds `city.pack`, which must lie next to the program. It is about 260 MB and is not in the repository; the CI job "Game models" builds it.

- Starts with a menu: level (Full HD to 8K Extreme), ray tracing, 1 or 3 runs, Before/After mark, benchmark, stress test and a free camera.
- One run has five tests: graphics 1 (24 s shootout), graphics 2 (16 s fire and water, three times the rays), processor (600 physics steps with 6000 loose things on all cores), memory (GB/s and random read time) and combined (480 frames with everything).
- Points: graphics = 100 x harmonic mean FPS, processor = 10 x steps/s, memory = 100 x GB/s, combined = 100 x FPS. Total = weighted harmonic mean (0.70, 0.15, 0.05, 0.10). The scale is our own and has nothing to do with other benchmarks.
- Results are kept in `%LOCALAPPDATA%\\AstralCity\\results.json`. An "After" result is compared with the newest "Before" with the same settings. Raise `score::VERSION` when a test changes.
- `--run` starts the benchmark right away and closes when done; `--json result.json`, `--label Before`, `--size 3840x2160`, `--materials 8192`, `--no-ray-tracing`, `--api dx12|vulkan`, `--passes`, `--seconds` (shortens all tests), `--window`.
- Graphics test 1 and the processor test are in afternoon sun (photographed sky, one sun ray per pixel), graphics test 2 and the combined test at night in rain. In the free camera N changes between them.
- `--scene 2|night|cpu|combined|menu|hud|results|look:x,y,z,x,y,z` chooses what `--shot` draws. The numbers on the example pages are made up and marked as examples.
- `--rays 4` uses more rays per pixel. `--extreme` is 4K, 8K materials and 4 rays; it needs a graphics card with a lot of memory.
- Pack pictures are 2K at most. The 8K materials are the ones painted by code (road, paving and metal detail).
- `--shot 5.6 --out picture` draws a picture instead. It works without a graphics card (Mesa llvmpipe on Linux, WARP on Windows).

`stats::compare` decides if a difference is certain: at least 3 runs on each side, no overlap between them, and at least 1 %.

Limits: results only compare with the same version, resolution, materials and ray tracing setting. It is not the FPS you get in another game.
