/*
 * A running screen as ArkUI sees it: one observed box per node, so a reply
 * from the session re-renders only the views of the nodes it names. Events go
 * to the session through the NAPI module (libcandelabra_napi.so); pictures are
 * drawn by Rust (resvg) and kept as pixel maps.
 */
import cnd from 'libcandelabra_napi.so';
import { image } from '@kit.ImageKit';
import { fileIo } from '@kit.CoreFileKit';
import { common } from '@kit.AbilityKit';
import { util } from '@kit.ArkTS';
import { NodeJson, ReplyJson, ResRef, ShellEffect, UIEvent, UINode, str } from './Protocol';

/** A node's view state: replaced when the node changes (views re-render on it). */
@ObservedV2
export class NodeBox {
  @Trace node: UINode;

  constructor(node: UINode) {
    this.node = node;
  }
}

/** The appearance: pictures drawn by Rust take its ink (set by the ability). */
@ObservedV2
export class Theme {
  @Trace dark: boolean = false;
}

export const THEME: Theme = new Theme();

/** What the shell does for a screen's effects (save, share, a file dialog, a report …). */
export type EffectHandler = (store: ScreenStore, effect: ShellEffect) => void;

/** The shell's file dialog: (screen, node, accepted endings / types, several) → `file` events on that node. */
export type FilePicker = (store: ScreenStore, node: string, accept: string[], multiple: boolean) => void;

/** What views need from the shell (set by the app when it starts). */
export class ShellHooks {
  static pick: FilePicker = (_store: ScreenStore, _node: string, _accept: string[], _multiple: boolean) => {};
}

/** A picture of a resource. */
class Drawn {
  key: string = '';
  map: image.PixelMap | undefined = undefined;
}

export class ScreenStore {
  /** For views made before their screen (never sends). */
  static readonly NONE: ScreenStore = new ScreenStore(0, undefined);

  readonly screen: number;
  readonly context: common.UIAbilityContext | undefined;
  rootId: string = 'root';
  ack: number = 0;
  onEffect: EffectHandler | undefined = undefined;
  private seq: number = 0;
  private boxes: Map<string, NodeBox> = new Map();
  private drawn: Map<string, Drawn> = new Map();
  /** Files the user picked, by the token the screen knows them by. */
  private files: Map<string, string> = new Map();
  private closed: boolean = false;

  constructor(screen: number, context: common.UIAbilityContext | undefined) {
    this.screen = screen;
    this.context = context;
    if (screen === 0) {
      return;
    }
    this.apply(cnd.snapshot(screen));
    cnd.setObserver(screen, () => {
      if (!this.closed) {
        this.apply(cnd.takeChanges(this.screen));
      }
    });
  }

  /** A screen by route in the state of a link; NONE when the route is no screen. */
  static open(route: string, env: string, link: string, context: common.UIAbilityContext): ScreenStore {
    const id = cnd.openScreen(route, env, link);
    return id === 0 ? ScreenStore.NONE : new ScreenStore(id, context);
  }

  close(): void {
    if (this.screen !== 0 && !this.closed) {
      this.closed = true;
      cnd.close(this.screen);
    }
  }

  /** The node's box (an empty one until the node comes). */
  box(id: string): NodeBox {
    const known = this.boxes.get(id);
    if (known !== undefined) {
      return known;
    }
    const empty = new NodeBox(new UINode());
    this.boxes.set(id, empty);
    return empty;
  }

  has(id: string): boolean {
    const b = this.boxes.get(id);
    return b !== undefined && b.node.kind.length > 0;
  }

  // ---- events

  /** Send an event built with the next sequence number. */
  send(event: (seq: number) => string): void {
    if (this.screen === 0 || this.closed) {
      return;
    }
    this.seq += 1;
    this.apply(cnd.dispatch(this.screen, event(this.seq)));
  }

  change(node: string, value: Object, live: boolean = false): void {
    this.send((seq: number) => UIEvent.change(seq, node, value, live));
  }

  press(node: string, item: string = ''): void {
    this.send((seq: number) => UIEvent.press(seq, node, item));
  }

  /** Something from the shell for the screen itself (a `data` event to its root). */
  tell(name: string, data: Object): void {
    this.send((seq: number) => UIEvent.data(seq, name, data));
  }

  setEnv(env: string): void {
    if (this.screen !== 0 && !this.closed) {
      this.apply(cnd.setEnv(this.screen, env));
    }
  }

  apply(reply: string | undefined): void {
    if (reply === undefined || reply.length === 0) {
      return;
    }
    let parsed: ReplyJson;
    try {
      parsed = JSON.parse(reply) as ReplyJson;
    } catch (e) {
      return;
    }
    const patch = parsed.patch;
    if (patch === undefined) {
      return;
    }
    this.rootId = patch.root ?? 'root';
    this.ack = Math.max(this.ack, patch.ack ?? 0);
    for (const j of (patch.changed ?? [])) {
      const node = UINode.of(j as NodeJson);
      const b = this.boxes.get(node.id);
      if (b === undefined) {
        this.boxes.set(node.id, new NodeBox(node));
      } else if (b.node.json !== node.json) {
        b.node = node;
      }
    }
    for (const id of (patch.removed ?? [])) {
      const b = this.boxes.get(id);
      if (b !== undefined) {
        b.node = new UINode();
      }
    }
    for (const fx of (parsed.effects ?? [])) {
      const effect = ShellEffect.of(fx);
      if (!this.answer(effect) && this.onEffect !== undefined) {
        this.onEffect(this, effect);
      }
    }
  }

  // ---- files

  /** A file the user picked: the screen is told its name and size and a token; its bytes go when it asks. */
  picked(node: string, uri: string): void {
    const token = uri;
    this.files.set(token, uri);
    const parts = uri.split('/');
    const name = decodeURIComponent(parts[parts.length - 1] ?? 'file');
    let size = 0;
    try {
      const f = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
      size = fileIo.statSync(f.fd).size;
      fileIo.closeSync(f);
    } catch (e) {
      size = 0;
    }
    this.send((seq: number) => UIEvent.file(seq, node, token, name, size));
  }

  /** Bytes for the screen (`file:<token>`, a fetch's id; empty: they could not be had). */
  give(name: string, bytes: ArrayBuffer): void {
    if (this.screen !== 0 && !this.closed) {
      this.apply(cnd.give(this.screen, name, bytes));
    }
  }

  /** What every shell does the same way: a picked file read, one of the app's own files fetched. */
  private answer(effect: ShellEffect): boolean {
    if (effect.fx === 'read_file') {
      const token = str(effect.fields, 'token');
      const uri = this.files.get(token) ?? token;
      this.give(`file:${token}`, readUri(uri));
      return true;
    }
    if (effect.fx === 'fetch') {
      const id = str(effect.fields, 'id');
      const url = str(effect.fields, 'url');
      // (an address without a scheme is one of the app's own files: the rawfile resources)
      this.give(id, url.indexOf('://') < 0 ? this.rawFile(url) : new ArrayBuffer(0));
      return true;
    }
    return false;
  }

  private rawFile(path: string): ArrayBuffer {
    if (this.context === undefined || path.startsWith('/') || path.split('/').some((p: string) => p === '..' || p === '')) {
      return new ArrayBuffer(0);
    }
    try {
      const bytes = this.context.resourceManager.getRawFileContentSync(path);
      return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
    } catch (e) {
      return new ArrayBuffer(0);
    }
  }

  // ---- resources and pictures

  /** A resource's text (SVG source, a report's Typst source, CSV …). */
  text(id: string): string | undefined {
    const r = cnd.resource(this.screen, id);
    return r === undefined ? undefined : r.text;
  }

  /** A resource's bytes (its text's bytes when it is text). */
  bytes(id: string): ArrayBuffer | undefined {
    const r = cnd.resource(this.screen, id);
    if (r === undefined) {
      return undefined;
    }
    if (r.bytes.byteLength > 0) {
      return r.bytes;
    }
    const encoded = new util.TextEncoder().encodeInto(r.text);
    return encoded.buffer.slice(encoded.byteOffset, encoded.byteOffset + encoded.byteLength);
  }

  /** An SVG picture saved as PNG `scale` times its size. */
  png(id: string, scale: number): ArrayBuffer | undefined {
    return cnd.picturePng(this.screen, id, scale);
  }

  /** An SVG resource drawn at `width` × `height` pixels with `ink` (`#rrggbb`). */
  drawnSvg(res: ResRef, width: number, height: number, ink: string): image.PixelMap | undefined {
    if (width <= 0 || height <= 0) {
      return undefined;
    }
    const key = `${res.key()}:${Math.round(width)}x${Math.round(height)}:${ink}`;
    const known = this.drawn.get(res.id);
    if (known !== undefined && known.key === key) {
      return known.map;
    }
    const d = new Drawn();
    d.key = key;
    const pic = cnd.rasterize(this.screen, res.id, Math.round(width), Math.round(height), ink);
    if (pic !== undefined && pic.width > 0) {
      d.map = image.createPixelMapSync(pic.pixels, {
        size: { width: pic.width, height: pic.height },
        srcPixelFormat: image.PixelMapFormat.RGBA_8888,
        pixelFormat: image.PixelMapFormat.RGBA_8888,
        alphaType: image.AlphaType.UNPREMUL,
      });
    }
    this.drawn.set(res.id, d);
    return d.map;
  }

  /** A picture file resource (PNG, JPEG) decoded. */
  picture(res: ResRef): image.PixelMap | undefined {
    const key = res.key();
    const known = this.drawn.get(res.id);
    if (known !== undefined && known.key === key) {
      return known.map;
    }
    const d = new Drawn();
    d.key = key;
    const r = cnd.resource(this.screen, res.id);
    if (r !== undefined) {
      try {
        if (r.mime === 'image/x-rgba') {
          d.map = image.createPixelMapSync(r.bytes, {
            size: { width: r.width, height: r.height },
            srcPixelFormat: image.PixelMapFormat.RGBA_8888,
            pixelFormat: image.PixelMapFormat.RGBA_8888,
            alphaType: image.AlphaType.UNPREMUL,
          });
        } else {
          d.map = image.createImageSource(r.bytes).createPixelMapSync();
        }
      } catch (e) {
        d.map = undefined;
      }
    }
    this.drawn.set(res.id, d);
    return d.map;
  }
}

/** A file's bytes by its URI (empty when it cannot be read). */
export function readUri(uri: string): ArrayBuffer {
  try {
    const f = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
    const size = fileIo.statSync(f.fd).size;
    const all = new Uint8Array(size);
    const chunk = new ArrayBuffer(Math.min(Math.max(size, 1), 1 << 20));
    let read = 0;
    while (read < size) {
      // (the option `offset` is the place in the file)
      const n = fileIo.readSync(f.fd, chunk, { offset: read, length: Math.min(chunk.byteLength, size - read) });
      if (n <= 0) {
        break;
      }
      all.set(new Uint8Array(chunk, 0, n), read);
      read += n;
    }
    fileIo.closeSync(f);
    return all.buffer;
  } catch (e) {
    return new ArrayBuffer(0);
  }
}
