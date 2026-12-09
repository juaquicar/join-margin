import init, { audit_browser } from "./wasm/join_margin.js";

const ready = init();
let layers;

self.addEventListener("message", async ({ data }) => {
  try {
    await ready;
    if (data.layers) layers = data.layers;
    const analysis = JSON.parse(audit_browser(layers.points, layers.zones, data.radius));
    self.postMessage({ id: data.id, ...analysis });
  } catch (error) {
    self.postMessage({ id: data.id, error: String(error) });
  }
});
