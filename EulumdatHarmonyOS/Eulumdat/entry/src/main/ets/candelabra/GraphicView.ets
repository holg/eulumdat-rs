/*
 * The `graphic` node: a picture in a world of its own (y down) with things
 * drawn over it. The base is drawn by Rust; handles are hit-tested here (a
 * finger's reach), keep their grip and send their place in the world. As the
 * web renderer: a press on a handle and a drag sends down / move / up, a tap
 * on it `tap`; on empty space a drawing tool (claims drag / all) gets down /
 * move / up, a tap goes to the screen with claims tap / all, a drag pans a
 * zoomed picture; two fingers pinch. A drag the graphic does not claim
 * scrolls the page.
 */
import { NodeBox, ScreenStore, THEME, Theme } from './ScreenStore';
import { ResRef, UIEvent, arr, bool, num, obj, str } from './Protocol';
import { inkOf } from './Output';

/** The part of the world shown and its scale (vp per world unit). */
class View {
  vx: number = 0;
  vy: number = 0;
  sx: number = 1;
  sy: number = 1;

  screenX(x: number): number {
    return (x - this.vx) * this.sx;
  }

  screenY(y: number): number {
    return (y - this.vy) * this.sy;
  }

  worldX(x: number): number {
    return this.vx + x / this.sx;
  }

  worldY(y: number): number {
    return this.vy + y / this.sy;
  }
}

class Held {
  id: string = '';
  x: number = 0;
  y: number = 0;
  gripX: number = 0;
  gripY: number = 0;
}

/** "#rrggbb" / "#rrggbbaa" as a canvas colour. */
function cssColor(text: string, otherwise: string): string {
  if (!text.startsWith('#')) {
    return otherwise;
  }
  const hex = text.substring(1);
  if (hex.length === 6) {
    return text;
  }
  if (hex.length === 8) {
    const r = parseInt(hex.substring(0, 2), 16);
    const g = parseInt(hex.substring(2, 4), 16);
    const b = parseInt(hex.substring(4, 6), 16);
    const a = parseInt(hex.substring(6, 8), 16) / 255;
    return `rgba(${r},${g},${b},${a})`;
  }
  return otherwise;
}

function point(o: Object): number[] {
  return Array.isArray(o) ? (o as Object[]).map((v: Object) => Number(v)) : [];
}

@ComponentV2
export struct GraphicNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local boxW: number = 0;
  @Local zoom: number = 1;
  private cx: number = Number.NaN;
  private cy: number = Number.NaN;
  private held: Held | undefined = undefined;
  private mode: string = '';
  private pinchBase: number = 1;
  private settings: RenderingContextSettings = new RenderingContextSettings(true);
  private ctx: CanvasRenderingContext2D = new CanvasRenderingContext2D(this.settings);

  // ---- the world and the view

  world(): number[] {
    const w = point(this.box.node.p['world'] ?? []);
    return w.length === 4 && w[2] > 0 && w[3] > 0 ? w : [0, 0, 1, 1];
  }

  zoomable(): boolean {
    const c = str(this.box.node.p, 'camera');
    return c === 'zoom' || c === 'pan_zoom';
  }

  claims(): string {
    return str(this.box.node.p, 'claims');
  }

  /** The picture's size in vp: the world's shape, `height` a maximum (the page's main picture: the window's). */
  boxH(): number {
    const w = this.world();
    let width = this.boxW;
    const asked = num(this.box.node.p, 'height') ?? 0;
    const maxH = bool(this.box.node.p, 'wheel') ? Math.max(this.getUIContext().px2vp(display_height()) - 180, 240) : (asked > 0 ? asked : 1e9);
    if (width * w[3] / w[2] > maxH) {
      width = maxH * w[2] / w[3];
    }
    return width * w[3] / w[2];
  }

  shownW(): number {
    const w = this.world();
    return this.boxH() * w[2] / w[3];
  }

  view(): View {
    const w = this.world();
    if (Number.isNaN(this.cx)) {
      this.cx = w[0] + w[2] / 2;
      this.cy = w[1] + w[3] / 2;
    }
    const vw = w[2] / this.zoom;
    const vh = w[3] / this.zoom;
    const v = new View();
    v.vx = Math.min(Math.max(this.cx - vw / 2, w[0]), w[0] + w[2] - vw);
    v.vy = Math.min(Math.max(this.cy - vh / 2, w[1]), w[1] + w[3] - vh);
    v.sx = this.shownW() / vw;
    v.sy = this.boxH() / vh;
    return v;
  }

  /** Zoom to `to` keeping the world point under (ax, ay) where it is, then move by (dx, dy) vp. */
  zoomAround(ax: number, ay: number, to: number, dx: number, dy: number): void {
    const v = this.view();
    const wx = v.worldX(ax);
    const wy = v.worldY(ay);
    const w = this.world();
    const z = Math.min(Math.max(to, 1), 16);
    const sx = this.shownW() / (w[2] / z);
    const sy = this.boxH() / (w[3] / z);
    this.zoom = z;
    this.cx = wx - ax / sx - dx / sx + w[2] / z / 2;
    this.cy = wy - ay / sy - dy / sy + w[3] / z / 2;
    this.draw();
  }

  tellCamera(): void {
    if (str(this.box.node.p, 'camera') !== 'pan_zoom') {
      return;
    }
    const v = this.view();
    const id = this.box.node.id;
    const rect = [v.vx, v.vy, this.shownW() / v.sx, this.boxH() / v.sy];
    this.store.send((seq: number) => UIEvent.camera(seq, id, rect, this.getUIContext().vp2px(1) * v.sx));
  }

  // ---- handles

  handles(): Record<string, Object>[] {
    return arr(this.box.node.p, 'overlay')
      .filter((o: Object) => typeof o === 'object' && str(o as Record<string, Object>, 'op') === 'handle')
      .map((o: Object) => o as Record<string, Object>);
  }

  hit(x: number, y: number): Record<string, Object> | undefined {
    const v = this.view();
    let best: Record<string, Object> | undefined = undefined;
    let bestD = Number.MAX_VALUE;
    for (const h of this.handles()) {
      const at = point(h['at'] ?? []);
      if (at.length < 2) {
        continue;
      }
      const r = (num(h, 'r') ?? 0) > 0 ? (num(h, 'r') ?? 6) : 6;
      const d = Math.hypot(v.screenX(at[0]) - x, v.screenY(at[1]) - y);
      if (d <= Math.max(r + 6, 22) && d < bestD) {
        best = h;
        bestD = d;
      }
    }
    return best;
  }

  /** Whether a drag starting at (x, y) is the graphic's (else the page scrolls). */
  claimsDragAt(x: number, y: number): boolean {
    const h = this.hit(x, y);
    return (h !== undefined && bool(h, 'draggable', true)) || this.claims() === 'drag' || this.claims() === 'all' ||
      (this.zoomable() && this.zoom > 1);
  }

  // ---- gestures

  panStart(x: number, y: number): void {
    const v = this.view();
    const h = this.hit(x, y);
    const id = this.box.node.id;
    if (h !== undefined && bool(h, 'draggable', true)) {
      const at = point(h['at'] ?? []);
      const held = new Held();
      held.id = str(h, 'id');
      held.x = at[0];
      held.y = at[1];
      held.gripX = at[0] - v.worldX(x);
      held.gripY = at[1] - v.worldY(y);
      this.held = held;
      this.mode = 'handle';
      this.store.send((seq: number) => UIEvent.handle(seq, id, held.id, 'down', held.x, held.y));
    } else if (this.claims() === 'drag' || this.claims() === 'all') {
      this.mode = 'pointer';
      const wx = v.worldX(x);
      const wy = v.worldY(y);
      this.store.send((seq: number) => UIEvent.pointer(seq, id, 'down', wx, wy, this.getUIContext().vp2px(1) * v.sx));
    } else {
      this.mode = 'pan';
    }
  }

  panMove(x: number, y: number, dx: number, dy: number): void {
    const v = this.view();
    const id = this.box.node.id;
    if (this.mode === 'handle' && this.held !== undefined) {
      const held = this.held;
      held.x = v.worldX(x) + held.gripX;
      held.y = v.worldY(y) + held.gripY;
      this.draw();
      this.store.send((seq: number) => UIEvent.handle(seq, id, held.id, 'move', held.x, held.y));
    } else if (this.mode === 'pointer') {
      const wx = v.worldX(x);
      const wy = v.worldY(y);
      this.store.send((seq: number) => UIEvent.pointer(seq, id, 'move', wx, wy, this.getUIContext().vp2px(1) * v.sx));
    } else if (this.mode === 'pan') {
      this.zoomAround(0, 0, this.zoom, dx, dy);
    }
  }

  panEnd(x: number, y: number): void {
    const v = this.view();
    const id = this.box.node.id;
    if (this.mode === 'handle' && this.held !== undefined) {
      const held = this.held;
      this.store.send((seq: number) => UIEvent.handle(seq, id, held.id, 'up', held.x, held.y));
    } else if (this.mode === 'pointer') {
      const wx = v.worldX(x);
      const wy = v.worldY(y);
      this.store.send((seq: number) => UIEvent.pointer(seq, id, 'up', wx, wy, this.getUIContext().vp2px(1) * v.sx));
    } else if (this.mode === 'pan') {
      this.tellCamera();
    }
    this.held = undefined;
    this.mode = '';
    this.draw();
  }

  tap(x: number, y: number, twice: boolean): void {
    const v = this.view();
    const id = this.box.node.id;
    const wx = v.worldX(x);
    const wy = v.worldY(y);
    const h = this.hit(x, y);
    if (!twice && h !== undefined) {
      const handle = str(h, 'id');
      this.store.send((seq: number) => UIEvent.handle(seq, id, handle, 'tap', wx, wy));
    } else if (twice && this.claims().length > 0 && this.claims() !== 'none') {
      this.store.send((seq: number) => UIEvent.pointer(seq, id, 'double_tap', wx, wy, this.getUIContext().vp2px(1) * v.sx));
    } else if (!twice && (this.claims() === 'tap' || this.claims() === 'all')) {
      this.store.send((seq: number) => UIEvent.pointer(seq, id, 'tap', wx, wy, this.getUIContext().vp2px(1) * v.sx));
    }
  }

  // ---- drawing

  /** Drawn again when the node or the appearance changed. */
  @Monitor('box.node', 'theme.dark')
  changed(_m: IMonitor): void {
    this.draw();
  }

  /** (read through a member: a monitor names a path from the component) */
  theme: Theme = THEME;

  draw(): void {
    const c = this.ctx;
    const W = this.shownW();
    const H = this.boxH();
    if (W <= 0 || H <= 0) {
      return;
    }
    c.clearRect(0, 0, W, H);
    const v = this.view();
    const w = this.world();
    const ink = inkOf(THEME.dark);
    const base = ResRef.of(obj(this.box.node.p, 'base'));
    if (base !== undefined) {
      const k = Math.min(this.zoom, 3);
      const map = str(this.box.node.p, 'base_kind') === 'image' ? this.store.picture(base) :
        this.store.drawnSvg(base, Math.min(this.getUIContext().vp2px(W) * k, 4096), Math.min(this.getUIContext().vp2px(H) * k, 4096), ink);
      if (map !== undefined) {
        c.drawImage(map, v.screenX(w[0]), v.screenY(w[1]), w[2] * v.sx, w[3] * v.sy);
      }
    }
    for (const item of arr(this.box.node.p, 'overlay')) {
      const op = item as Record<string, Object>;
      const kind = str(op, 'op');
      if (kind === 'path') {
        const pts = arr(op, 'points').map((p: Object) => point(p));
        if (pts.length < 2) {
          continue;
        }
        c.beginPath();
        pts.forEach((p: number[], i: number) => {
          if (i === 0) {
            c.moveTo(v.screenX(p[0]), v.screenY(p[1]));
          } else {
            c.lineTo(v.screenX(p[0]), v.screenY(p[1]));
          }
        });
        if (bool(op, 'closed')) {
          c.closePath();
          if (str(op, 'fill').length > 0) {
            c.fillStyle = cssColor(str(op, 'fill'), ink);
            c.fill();
          }
        }
        if (str(op, 'stroke').length > 0) {
          // (sizes in the world's units unless `px`; an empty stroke draws no line)
          const k = str(op, 'width_in') === 'px' ? 1 : v.sx;
          c.lineWidth = Math.max(((num(op, 'width') ?? 0) > 0 ? (num(op, 'width') ?? 1) : 1) * k, 0.5);
          const dash = arr(op, 'dash').map((d: Object) => Number(d) * k);
          c.setLineDash(dash.length >= 2 && dash[0] > 0 && dash[1] > 0 ? [dash[0], dash[1]] : []);
          c.strokeStyle = cssColor(str(op, 'stroke'), ink);
          c.stroke();
          c.setLineDash([]);
        }
      } else if (kind === 'circle') {
        const at = point(op['at'] ?? []);
        if (at.length < 2) {
          continue;
        }
        const r = (num(op, 'r') ?? 0) * (str(op, 'r_in') === 'px' ? 1 : v.sx);
        c.beginPath();
        c.arc(v.screenX(at[0]), v.screenY(at[1]), Math.max(r, 0.5), 0, Math.PI * 2);
        if (str(op, 'fill').length > 0) {
          c.fillStyle = cssColor(str(op, 'fill'), ink);
          c.fill();
        }
        if (str(op, 'stroke').length > 0) {
          c.lineWidth = 1;
          c.strokeStyle = cssColor(str(op, 'stroke'), ink);
          c.stroke();
        }
      } else if (kind === 'text') {
        const at = point(op['at'] ?? []);
        if (at.length < 2) {
          continue;
        }
        c.font = `${(num(op, 'size') ?? 0) > 0 ? (num(op, 'size') ?? 11) : 11}vp sans-serif`;
        c.fillStyle = cssColor(str(op, 'color'), ink);
        const align = str(op, 'align');
        c.textAlign = align === 'center' ? 'center' : align === 'end' ? 'end' : 'start';
        c.fillText(str(op, 'text'), v.screenX(at[0]), v.screenY(at[1]));
      } else if (kind === 'image') {
        const rect = point(op['rect'] ?? []);
        const res = ResRef.of(obj(op, 'resource'));
        if (rect.length < 4 || res === undefined) {
          continue;
        }
        const map = this.store.picture(res);
        if (map !== undefined) {
          const o = num(op, 'opacity') ?? 0;
          c.globalAlpha = o > 0 && o < 1 ? o : 1;
          c.drawImage(map, v.screenX(rect[0]), v.screenY(rect[1]), rect[2] * v.sx, rect[3] * v.sy);
          c.globalAlpha = 1;
        }
      } else if (kind === 'handle') {
        const id = str(op, 'id');
        const held = this.held;
        let at = point(op['at'] ?? []);
        if (held !== undefined && held.id === id) {
          at = [held.x, held.y];
        }
        if (at.length < 2) {
          continue;
        }
        const r = (num(op, 'r') ?? 0) > 0 ? (num(op, 'r') ?? 6) : 6;
        const x = v.screenX(at[0]);
        const y = v.screenY(at[1]);
        c.beginPath();
        c.arc(x, y, r, 0, Math.PI * 2);
        const fill = cssColor(str(op, 'color'), '#3B82F6');
        if (fill !== 'rgba(0,0,0,0)') {
          c.fillStyle = fill;
          c.fill();
        }
        c.lineWidth = 2;
        c.strokeStyle = bool(op, 'active') ? '#3B82F6' : '#FFFFFF';
        c.stroke();
        if (str(op, 'label').length > 0) {
          c.font = '11vp sans-serif';
          c.fillStyle = ink;
          c.textAlign = 'start';
          c.fillText(str(op, 'label'), x + r + 3, y + 4);
        }
      }
    }
  }

  build() {
    Column({ space: 4 }) {
      Canvas(this.ctx)
        .width(this.shownW())
        .height(this.boxH())
        .onReady(() => this.draw())
        .onGestureJudgeBegin((info: GestureInfo, event: BaseGestureEvent) => {
          // a one-finger drag is the graphic's only where it claims it: else the page scrolls
          if (info.type === GestureControl.GestureType.PAN_GESTURE && event.fingerList.length > 0) {
            const f = event.fingerList[0];
            return this.claimsDragAt(f.localX, f.localY) ? GestureJudgeResult.CONTINUE : GestureJudgeResult.REJECT;
          }
          if (info.type === GestureControl.GestureType.PINCH_GESTURE) {
            return this.zoomable() ? GestureJudgeResult.CONTINUE : GestureJudgeResult.REJECT;
          }
          return GestureJudgeResult.CONTINUE;
        })
        .gesture(
          GestureGroup(GestureMode.Exclusive,
            PinchGesture()
              .onActionStart(() => {
                this.pinchBase = this.zoom;
              })
              .onActionUpdate((e: GestureEvent) => {
                this.zoomAround(e.pinchCenterX, e.pinchCenterY, this.pinchBase * e.scale, 0, 0);
              })
              .onActionEnd(() => this.tellCamera()),
            PanGesture({ fingers: 1, distance: 4 })
              .onActionStart((e: GestureEvent) => {
                const f = e.fingerList[0];
                this.panStart(f.localX - e.offsetX, f.localY - e.offsetY);
                this.panMove(f.localX, f.localY, e.offsetX, e.offsetY);
              })
              .onActionUpdate((e: GestureEvent) => {
                const f = e.fingerList[0];
                if (f !== undefined) {
                  this.panMove(f.localX, f.localY, 0, 0);
                }
              })
              .onActionEnd((e: GestureEvent) => {
                const f = e.fingerList[0];
                this.panEnd(f !== undefined ? f.localX : 0, f !== undefined ? f.localY : 0);
              }),
            TapGesture({ count: 2 })
              .onAction((e: GestureEvent) => {
                const f = e.fingerList[0];
                if (f !== undefined) {
                  this.tap(f.localX, f.localY, true);
                }
              }),
            TapGesture({ count: 1 })
              .onAction((e: GestureEvent) => {
                const f = e.fingerList[0];
                if (f !== undefined) {
                  this.tap(f.localX, f.localY, false);
                }
              })
          )
        )
      if (this.zoomable()) {
        // (under the picture: over it they would cover its own legend)
        Row({ space: 4 }) {
          Button('+').onClick(() => {
            this.zoomAround(this.shownW() / 2, this.boxH() / 2, this.zoom * 1.5, 0, 0);
            this.tellCamera();
          })
          Button('−').enabled(this.zoom > 1).onClick(() => {
            this.zoomAround(this.shownW() / 2, this.boxH() / 2, this.zoom / 1.5, 0, 0);
            this.tellCamera();
          })
          Button('↺').enabled(this.zoom > 1).onClick(() => {
            const w = this.world();
            this.zoom = 1;
            this.cx = w[0] + w[2] / 2;
            this.cy = w[1] + w[3] / 2;
            this.draw();
            this.tellCamera();
          })
        }
        .width(this.shownW())
        .justifyContent(FlexAlign.End)
      }
    }
    .width('100%')
    .onAreaChange((_old: Area, now: Area) => {
      this.boxW = Number(now.width);
      this.draw();
    })
  }
}

/** The window's height in px (the page's main picture is as high as the window less the bars). */
function display_height(): number {
  return AppStorage.get<number>('candelabra.windowHeight') ?? 1600;
}
