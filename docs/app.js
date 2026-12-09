const $ = id => document.getElementById(id);
const radius = $("radius");
const canvas = $("map");
const ctx = canvas.getContext("2d");
const worker = new Worker("worker.js", { type: "module" });
const scenarios = {
  fiber: "Fibre coverage",
  district: "District assignment",
  geofence: "Vehicle geofence",
  custom: "Your GeoJSON",
};
let layerPaths = [];
let lastSelection = "";
let report;
let witnesses;
let filename = "fiber";
let request = 0;
let version = 0;
let pendingLayers;
let timer;
let zoomed = false;

function error(message) {
  $("summary").textContent = message;
  $("summary").classList.add("risk-text");
  $("export").disabled = true;
}

function clear() {
  report = null;
  witnesses = null;
  layerPaths = [];
  pendingLayers = undefined;
  lastSelection = "";
  request++;
  clearTimeout(timer);
  $("rows").replaceChildren();
  $("table-note").hidden = true;
  $("metric").textContent = "—";
  $("margin").textContent = "—";
  $("detail").textContent = "";
  $("point").replaceChildren(new Option("No point selected"));
  $("point").disabled = true;
  $("export").disabled = true;
  $("zoom").disabled = true;
  setZoom(false);
}

function run() {
  if (!pendingLayers && !layerPaths.length) return;
  const layers = pendingLayers;
  pendingLayers = undefined;
  worker.postMessage({ id: ++request, radius: Number(radius.value), layers });
}

function load(points, zones) {
  const options = JSON.parse(zones).features;
  if (!Array.isArray(options)) throw Error("The zone file must be a GeoJSON FeatureCollection.");
  layerPaths = options.map(feature => {
    const { type, coordinates } = feature.geometry;
    return {
      id: String(feature.id ?? feature.properties?.id ?? ""),
      polygons: type === "Polygon" ? [coordinates] : type === "MultiPolygon" ? coordinates : [],
    };
  });
  pendingLayers = { points, zones };
  $("summary").textContent = "Running audit…";
  run();
}

async function scenario() {
  const ticket = ++version;
  clear();
  filename = $("demo").value;
  $("scenario-label").textContent = scenarios[filename].toUpperCase();
  $("dataset-kind").textContent = filename === "custom" ? "LOCAL FILES" : "SYNTHETIC SCENARIO";
  $("uploads").hidden = filename !== "custom";
  if (filename === "custom") {
    $("summary").textContent = "Choose two local GeoJSON files.";
    return;
  }
  $("summary").textContent = "Loading audit engine…";
  try {
    const [points, zones] = await Promise.all(["points", "zones"].map(async layer => {
      const result = await fetch(`examples/${filename}-${layer}.geojson`);
      if (!result.ok) throw Error(`Could not load the ${layer} example.`);
      return result.text();
    }));
    if (ticket === version) load(points, zones);
  } catch (problem) {
    if (ticket === version) error(problem.message);
  }
}

function formatted(value) {
  if (value > 0 && value < 0.01) return "<0.01 m";
  return new Intl.NumberFormat("en", { maximumFractionDigits: 2 }).format(value) + " m";
}

function selectPoint() {
  const point = report?.points.find(item => item.id === $("point").value);
  lastSelection = point?.id ?? "";
  $("margin").textContent = point ? formatted(point.nearest.distance_m) : "—";
  $("detail").textContent = point
    ? `To ${point.nearest.zone_id}. ${point.reachable.length} reachable zone edges at ${formatted(point.radius_m)}.`
    : "";
  draw();
}

function render() {
  $("summary").classList.remove("risk-text");
  $("metric").textContent = `${report.sensitive_count} / ${report.point_count}`;
  $("summary").textContent = "Points with a boundary within their radius";
  const pointSelect = $("point");
  if (pointSelect.options.length !== report.points.length || !report.points.some(point => point.id === lastSelection)) {
    pointSelect.replaceChildren(...report.points.map(point => new Option(point.id, point.id)));
  }
  if (lastSelection) pointSelect.value = lastSelection;
  pointSelect.disabled = !report.points.length;
  $("export").disabled = false;
  $("zoom").disabled = !report.points.length;
  const rows = document.createDocumentFragment();
  for (const point of report.points.slice(0, 100)) {
    const row = document.createElement("tr");
    const header = document.createElement("th");
    header.scope = "row";
    header.textContent = point.id;
    row.append(header);
    const memberships = [...point.inside, ...point.on_boundary.map(zone => `${zone} (edge)`)];
    for (const value of [
      memberships.join(", ") || "Outside",
      point.nearest.zone_id,
      formatted(point.nearest.distance_m),
      formatted(point.radius_m),
      point.reachable.length ? "Sensitive" : "Stable",
    ]) {
      const cell = document.createElement("td");
      cell.textContent = value;
      if (value === "Sensitive") cell.className = "risk-text";
      row.append(cell);
    }
    rows.append(row);
  }
  $("rows").replaceChildren(rows);
  $("table-note").hidden = report.point_count <= 100;
  $("table-note").textContent = "First 100 points shown. The download includes every point.";
  selectPoint();
}

worker.addEventListener("message", ({ data }) => {
  if (data.id !== request) return;
  if (data.error) {
    error(data.error);
    return;
  }
  report = data.report;
  witnesses = data.witness_geojson;
  render();
});
worker.addEventListener("error", () => error("The browser could not load the audit engine. Try the CLI or reload."));

$("demo").addEventListener("change", scenario);
$("point").addEventListener("change", selectPoint);
$("zoom").addEventListener("click", () => setZoom(!zoomed));

function setZoom(next) {
  zoomed = next;
  $("zoom").setAttribute("aria-pressed", String(next));
  draw();
}
radius.addEventListener("input", () => {
  $("radius-value").value = `${radius.value} m`;
  clearTimeout(timer);
  timer = setTimeout(run, 75);
});
$("uploads").addEventListener("submit", async event => {
  event.preventDefault();
  const ticket = ++version;
  const pointsFile = $("points").files[0];
  const zonesFile = $("zones").files[0];
  clear();
  if (!pointsFile || !zonesFile) return error("Choose both a point layer and a zone layer.");
  if (Math.max(pointsFile.size, zonesFile.size) > 5_000_000) {
    return error("Browser input is limited to 5 MB per file. Use the CLI for larger layers.");
  }
  try {
    const [points, zones] = await Promise.all([pointsFile.text(), zonesFile.text()]);
    if (ticket === version) load(points, zones);
  } catch (problem) {
    if (ticket === version) error(problem.message);
  }
});
$("export").addEventListener("click", () => {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([JSON.stringify(witnesses, null, 2)], { type: "application/geo+json" }));
  link.download = `join-margin-${filename}-witnesses.geojson`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 5000);
});

function draw() {
  const { width, height } = canvas.getBoundingClientRect();
  const ratio = window.devicePixelRatio || 1;
  canvas.width = width * ratio;
  canvas.height = height * ratio;
  ctx.scale(ratio, ratio);
  ctx.strokeStyle = "#203039";
  ctx.beginPath();
  for (let x = 14; x < width; x += 24) { ctx.moveTo(x, 0); ctx.lineTo(x, height); }
  for (let y = 16; y < height; y += 24) { ctx.moveTo(0, y); ctx.lineTo(width, y); }
  ctx.stroke();
  if (!report || width < 100) return;

  const [lonScale, latScale] = report.metres_per_degree;
  let west = Infinity, east = -Infinity, south = Infinity, north = -Infinity;
  function extend([lon, lat]) {
    west = Math.min(west, lon); east = Math.max(east, lon);
    south = Math.min(south, lat); north = Math.max(north, lat);
  }
  for (const layer of layerPaths) for (const polygon of layer.polygons) for (const path of polygon) for (const at of path) extend(at);
  for (const point of report.points) extend(point.position);
  const chosen = report.points.find(point => point.id === lastSelection);
  let midX = (east + west) / 2;
  let midY = (north + south) / 2;
  let scale = Math.min((width - 72) / ((east - west) * lonScale), (height - 110) / ((north - south) * latScale));
  if (zoomed && chosen) {
    [midX, midY] = chosen.position;
    const extent = Math.max(2, chosen.radius_m, chosen.nearest.distance_m);
    scale = Math.max(scale, Math.min(width - 72, height - 110) / (extent * 2.6));
  }
  function project([lon, lat]) {
    return [width / 2 + (lon - midX) * lonScale * scale, height / 2 - (lat - midY) * latScale * scale];
  }

  const outlines = ["#6eae9d", "#73a9c5", "#b28ac6"];
  const fills = ["#386b60", "#355c70", "#6a496a"];
  for (const [index, layer] of layerPaths.entries()) {
    ctx.beginPath();
    for (const polygon of layer.polygons) for (const ring of polygon) {
      ring.forEach((at, i) => {
        const xy = project(at);
        if (i === 0) ctx.moveTo(...xy);
        else ctx.lineTo(...xy);
      });
      ctx.closePath();
    }
    ctx.globalAlpha = 0.38;
    ctx.fillStyle = fills[index % fills.length];
    ctx.fill("evenodd");
    ctx.globalAlpha = 1;
    ctx.strokeStyle = outlines[index % outlines.length];
    ctx.lineWidth = 1.7;
    ctx.stroke();
  }

  for (const point of report.points) {
    if (point === chosen) continue;
    const at = project(point.position);
    ctx.beginPath();
    ctx.arc(...at, 3.75, 0, Math.PI * 2);
    ctx.fillStyle = point.reachable.length ? "#ffba78" : "#a2edca";
    ctx.fill();
  }
  if (chosen) {
    const at = project(chosen.position);
    const boundary = project(chosen.nearest.boundary);
    ctx.beginPath();
    ctx.arc(...at, Math.min(chosen.radius_m * scale, 2 * Math.hypot(width, height)), 0, Math.PI * 2);
    ctx.fillStyle = "#ffba782d";
    ctx.fill();
    ctx.strokeStyle = "#ffba78";
    ctx.setLineDash([5, 5]);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.beginPath();
    ctx.moveTo(...at);
    ctx.lineTo(...boundary);
    ctx.strokeStyle = "#f3f5ff";
    ctx.lineWidth = 2.5;
    ctx.stroke();
    ctx.fillStyle = "#f3f5ff";
    ctx.fillRect(boundary[0] - 3, boundary[1] - 3, 6, 6);
    ctx.beginPath();
    ctx.arc(...at, 5.5, 0, Math.PI * 2);
    ctx.fillStyle = chosen.reachable.length ? "#ffba78" : "#a2edca";
    ctx.fill();
    ctx.font = "600 12px monospace";
    ctx.strokeStyle = "#121b20";
    ctx.lineWidth = 4;
    const maxLabel = Math.min(130, width - 18);
    const lx = Math.max(9, Math.min(at[0] + 10, width - maxLabel - 9));
    const label = chosen.id.length > 18 ? chosen.id.slice(0, 17) + "…" : chosen.id;
    ctx.strokeText(label, lx, at[1] - 10, maxLabel);
    ctx.fillText(label, lx, at[1] - 10, maxLabel);
  }

  const maxMetres = 70 / scale;
  const base = 10 ** Math.floor(Math.log10(maxMetres));
  const measure = [5, 2, 1].map(n => n * base).find(n => n <= maxMetres);
  ctx.fillStyle = "#adc3c3";
  ctx.fillRect(17, height - 19, measure * scale, 2);
  ctx.font = "11px monospace";
  ctx.fillText(formatted(measure), 17, height - 24);
}

new ResizeObserver(draw).observe(canvas);
scenario();
