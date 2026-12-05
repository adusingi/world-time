// Stand-in for `three/webgpu` and `three/tsl` (see the alias in vite.config.ts).
//
// three-globe imports both at the top level, but only its heatmaps layer uses
// them (a WebGPU compute pass). The globe here draws polygons, arcs and labels
// only, so that code never runs. Without this alias the bundle carries a second
// copy of the three.js core plus the whole WebGPU renderer: about 640 kB of the
// 1.28 MB three.js chunk. If a future globe uses heatmapsData, remove the alias.
//
// The names are the ones three-globe imports; Rollup reports a missing one.

function unavailable(): never {
  throw new Error("three/webgpu is not bundled (see src/noWebgpu.ts)");
}

export class WebGPURenderer {
  constructor() {
    unavailable();
  }
}

export class StorageInstancedBufferAttribute {
  constructor() {
    unavailable();
  }
}

export const Fn = unavailable;
export const If = unavailable;
export const Loop = unavailable;
export const uniform = unavailable;
export const storage = unavailable;
export const float = unavailable;
export const instanceIndex = undefined;
export const sqrt = unavailable;
export const sin = unavailable;
export const cos = unavailable;
export const asin = unavailable;
export const exp = unavailable;
export const negate = unavailable;
