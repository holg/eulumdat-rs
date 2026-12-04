/*
 * Candelabra's screens (candelabra_napi.cpp over the Rust library's `cnd_*`).
 * A screen is a number (0: none); JSON text goes both ways (docs/ui-protocol.md).
 */

/** A resource a node names: its media type, its text or its bytes (RGBA for `image/x-rgba`). */
export interface Resource {
  mime: string;
  text: string;
  bytes: ArrayBuffer;
  width: number;
  height: number;
}

/** A picture drawn by Rust: straight RGBA. */
export interface Picture {
  pixels: ArrayBuffer;
  width: number;
  height: number;
}

export const protocol: () => number;
export const openScreen: (route: string, env: string, link: string) => number;
export const close: (screen: number) => void;
export const snapshot: (screen: number) => string;
export const dispatch: (screen: number, event: string) => string;
export const takeChanges: (screen: number) => string;
export const setEnv: (screen: number, env: string) => string;
export const give: (screen: number, name: string, bytes: ArrayBuffer) => string;
export const working: (screen: number) => boolean;
export const resource: (screen: number, id: string) => Resource | undefined;
export const rasterize: (screen: number, id: string, width: number, height: number, ink: string) => Picture | undefined;
export const picturePng: (screen: number, id: string, scale: number) => ArrayBuffer | undefined;
export const setObserver: (screen: number, changed: () => void) => void;
export const report: (screen: number, typst: string) => Promise<ArrayBuffer>;
export const reportDone: (screen: number, ok: boolean, error: string) => string;
export const catalog: (env: string, developer: boolean) => string;
export const appOpenFile: (name: string, bytes: ArrayBuffer) => string;
export const useProjectFolder: (folder: string, lang: string) => void;
export const setLanguage: (lang: string) => void;
