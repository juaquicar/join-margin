# Join Margin

**How far can a GPS point move before its spatial join changes?**

Join Margin gives every point a **distance in metres**, a **zone edge you can inspect**, and the **zones reachable within its error radius**. Run it on fibre cabinets, municipal assets, geofences, or any local point-to-polygon join.

[Try the interactive demo](https://juaquicar.github.io/join-margin/) · [Read the technical dossier](https://juaquicar.github.io/join-margin/#method) · [Watch in English or Spanish](https://juaquicar.github.io/join-margin/#films)

![The interactive fibre example shows an uncertainty circle and a witness to the shared sector boundary](docs/preview.webp)

In the synthetic fibre demo, **CAB-17 is 2.94 m from the next sector**. At a 12 m radius, **6 of 10 cabinets** can reach at least one boundary. The browser runs the Rust engine through WebAssembly, and uploaded files stay on your device.

## Try it locally

Clone the repo with a stable Rust toolchain installed.

```sh
git clone https://github.com/juaquicar/join-margin.git
cd join-margin
cargo run --release --locked -- \
  --points docs/examples/fiber-points.geojson \
  --zones docs/examples/fiber-zones.geojson \
  --radius 12 \
  --witnesses witnesses.geojson > report.json
```

Open `witnesses.geojson` next to the source layers in QGIS. Use a new path for each run. The report goes to stdout. Add `--max-sensitive 0` to gate a CI job. The CLI exits with code 2 when the count exceeds the limit, after producing the report and optional witness layer. Input or I/O errors exit with code 1.

## Inputs and result

- **Points** and **zones** are WGS84 GeoJSON FeatureCollections. Each feature needs a unique string or integer `id`, either at the feature level or in `properties.id`.
- Points use `Point`. Zones use valid `Polygon` or `MultiPolygon`, including holes and multiple parts. Features may overlap across zone IDs.
- The combined footprint must span at most 2° on each axis, within ±80° latitude, without crossing the antimeridian. Distances use a local equirectangular approximation on a sphere with radius 6,371,008.8 m. Use it for local audits and account for projection error near operational thresholds.
- Set one radius for the audit, with optional per-point `properties.radius_m` overrides. The Web demo slider covers 0–60 m, while the CLI and per-point values can go higher.
- `inside` and `on_boundary` preserve every matching zone. A point is **sensitive** when its closed error disk touches at least one zone edge. Tangency counts, as does a recorded point on an edge. Geometry is held fixed and the disk describes allowed positions rather than a probability distribution.
- `nearest` returns the closest edge globally. `reachable` returns one closest edge per zone touched by the uncertainty disk. Indices are zero-based, with ring 0 for the exterior. Witness GeoJSON includes one line per point, or a point geometry when the recorded position is already on an edge.

The engine uses two R-trees. Polygon bounding boxes narrow point-in-polygon checks. A nearest-first traversal over boundary segments yields the margin and reachable zones without random sampling. Floating-point comparisons use a tiny tolerance around boundaries.

## Develop

```sh
cargo test --locked
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
scripts/build-web.sh
python3 -m http.server 8765 -d docs
```

Pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). A small input pair and the expected boundary or membership make a useful test case. See the [film sources](media/README.md) to reproduce the documentary.

## Related work

[OpenGeo.Tools](https://opengeo.tools/techniques/spatial-joins) shows how a spatial join can preserve ambiguous memberships, and its [join sensitivity experiment](https://opengeo.tools/techniques/foundations/keys-quality-and-joins) shows how positional error can affect eligibility. Join Margin packages nearest-edge uncertainty audits as a local browser tool, a Rust CLI, a QGIS witness layer, and a CI gate.

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
