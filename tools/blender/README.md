# Blender

A trial of making the game's models in Blender (2026-12-31), and of drawing still art of them with it.

Blender comes as a Python package; the program itself is needed only to change a model by hand. It wants
the Python version it was built for, 3.13 for 5.2:

    uv venv --python 3.13 /tmp/blender && uv pip install --python /tmp/blender/bin/python bpy==5.2.6
    /tmp/blender/bin/python tools/blender/heavy_tank.py heavy_tank.blend
    /tmp/blender/bin/python tools/blender/preview.py heavy_tank.blend heavy_tank.png

| File | What it is |
| --- | --- |
| `kit.py` | Solids, cuts, and `export`, which writes `assets/models/*.model` |
| `heavy_tank.py`, `air_superiority.py` | The two models of the trial |
| `preview.py` | A quick picture of a saved scene |
| `key_art.py` | Still art of the game's own models, whatever they were made in, from `examples/unit_obj.rs` |

`src/render/meshes/modeled.rs` reads a model. It holds flat faces, so the game rounds its edges, shades its
corners and makes its far models as it does for the rest, and every test of a shape holds for it. With
`CALCULUS_MODELS=assets/models` the game reads the files there in place of those built in, so a change shows
without building again. Portraits must still be redrawn.

A model takes about 12 KB of the browser build a shape, and the build is close to the most Cloudflare takes:
past some 30 shapes, they would have to be downloaded beside it.
