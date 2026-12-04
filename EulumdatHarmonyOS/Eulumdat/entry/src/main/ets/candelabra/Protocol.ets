/*
 * The protocol of shared screens (Rust: eulumdat_app::ui, docs/ui-protocol.md)
 * as ArkTS values. A screen is a flat table of nodes addressed by id; a reply
 * from the session carries the nodes that changed. Nothing here knows a tool.
 */

/** The protocol this renderer is written for. */
export const RENDERER_PROTOCOL: number = 1;

/** The node kinds of protocol v1. */
export const KINDS: string[] = [
  'screen', 'split', 'section', 'stack', 'tabs', 'list', 'divider',
  'number', 'choice', 'toggle', 'text', 'text_area', 'button', 'file_pick',
  'label', 'value', 'notice', 'progress', 'table', 'card', 'document',
  'graphic', 'viewport', 'dialog',
];

/** A node as it is sent. */
export interface NodeJson {
  id?: string;
  k?: string;
  p?: Record<string, Object>;
  c?: string[];
  label?: string;
  help?: string;
  enabled?: boolean;
  tone?: string;
  facts?: Record<string, string>;
  hook?: string;
}

export interface PatchJson {
  rev?: number;
  ack?: number;
  root?: string;
  changed?: NodeJson[];
  removed?: string[];
}

export interface ReplyJson {
  patch?: PatchJson;
  effects?: Record<string, Object>[];
}

// ---- reading what the protocol writes (defaults are left out)

export function str(o: Record<string, Object> | undefined, key: string): string {
  if (o === undefined) {
    return '';
  }
  const v = o[key];
  return v === undefined || v === null ? '' : `${v}`;
}

export function num(o: Record<string, Object> | undefined, key: string): number | undefined {
  if (o === undefined) {
    return undefined;
  }
  const v = o[key];
  if (v === undefined || v === null) {
    return undefined;
  }
  const n = Number(v);
  return Number.isNaN(n) ? undefined : n;
}

export function bool(o: Record<string, Object> | undefined, key: string, otherwise: boolean = false): boolean {
  if (o === undefined) {
    return otherwise;
  }
  const v = o[key];
  return v === undefined || v === null ? otherwise : v === true;
}

export function arr(o: Record<string, Object> | undefined, key: string): Object[] {
  if (o === undefined) {
    return [];
  }
  const v = o[key];
  return Array.isArray(v) ? v as Object[] : [];
}

export function obj(o: Record<string, Object> | undefined, key: string): Record<string, Object> | undefined {
  if (o === undefined) {
    return undefined;
  }
  const v = o[key];
  return v === undefined || v === null || Array.isArray(v) || typeof v !== 'object' ? undefined : v as Record<string, Object>;
}

export function strings(o: Record<string, Object> | undefined, key: string): string[] {
  return arr(o, key).map((v: Object) => `${v}`);
}

export function objects(o: Record<string, Object> | undefined, key: string): Record<string, Object>[] {
  return arr(o, key).filter((v: Object) => v !== null && typeof v === 'object' && !Array.isArray(v))
    .map((v: Object) => v as Record<string, Object>);
}

/** One node of a screen. */
export class UINode {
  id: string = '';
  kind: string = '';
  p: Record<string, Object> = {};
  children: string[] = [];
  label: string = '';
  help: string = '';
  enabled: boolean = true;
  tone: string = '';
  hook: string = '';
  /** The node as it came (equal text: nothing changed). */
  json: string = '';

  static of(j: NodeJson): UINode {
    const n = new UINode();
    n.id = j.id ?? '';
    n.kind = KINDS.indexOf(j.k ?? '') >= 0 ? (j.k ?? '') : '';
    n.p = j.p ?? {};
    n.children = j.c ?? [];
    n.label = j.label ?? '';
    n.help = j.help ?? '';
    n.enabled = j.enabled ?? true;
    n.tone = j.tone ?? '';
    n.hook = j.hook ?? '';
    n.json = JSON.stringify(j);
    return n;
  }

  options(): Option[] {
    return objects(this.p, 'options').map((o: Record<string, Object>) => Option.of(o));
  }

  menu(): Option[] {
    return objects(this.p, 'menu').map((o: Record<string, Object>) => Option.of(o));
  }

  actions(): Action[] {
    return objects(this.p, 'actions').map((o: Record<string, Object>) => Action.of(o));
  }
}

/** One option of a choice, a tab bar or a menu. */
export class Option {
  key: string = '';
  label: string = '';
  group: string = '';
  icon: string = '';
  color: string = '';
  enabled: boolean = true;

  static of(o: Record<string, Object>): Option {
    const x = new Option();
    x.key = str(o, 'key');
    x.label = str(o, 'label');
    x.group = str(o, 'group');
    x.icon = str(o, 'icon');
    x.color = str(o, 'color');
    x.enabled = bool(o, 'enabled', true);
    return x;
  }

  title(): string {
    return this.icon.length > 0 ? `${this.icon} ${this.label}` : this.label;
  }
}

/** A small button of a screen, a notice or a dialog. */
export class Action {
  id: string = '';
  title: string = '';
  icon: string = '';
  enabled: boolean = true;

  static of(o: Record<string, Object>): Action {
    const x = new Action();
    x.id = str(o, 'id');
    x.title = str(o, 'title');
    x.icon = str(o, 'icon');
    x.enabled = bool(o, 'enabled', true);
    return x;
  }
}

/** A resource as a node names it: fetched again when `rev` changes. */
export class ResRef {
  id: string = '';
  rev: number = 0;

  static of(o: Record<string, Object> | undefined): ResRef | undefined {
    if (o === undefined || str(o, 'id').length === 0) {
      return undefined;
    }
    const r = new ResRef();
    r.id = str(o, 'id');
    r.rev = num(o, 'rev') ?? 0;
    return r;
  }

  key(): string {
    return `${this.id}@${this.rev}`;
  }
}

/** What a screen asks its shell to do. */
export class ShellEffect {
  fx: string = '';
  fields: Record<string, Object> = {};

  static of(o: Record<string, Object>): ShellEffect {
    const e = new ShellEffect();
    e.fx = str(o, 'fx');
    e.fields = o;
    return e;
  }

  /** An intent's name, else ''. */
  intent(): string {
    return this.fx === 'intent' ? str(this.fields, 'name') : '';
  }
}

/** Events for the screen, as JSON text. */
export class UIEvent {
  static change(seq: number, node: string, value: Object, live: boolean = false): string {
    const e: Record<string, Object> = {
      'seq': seq, 'node': node, 'e': 'change', 'value': value, 'phase': live ? 'live' : 'commit'
    };
    return JSON.stringify(e);
  }

  static press(seq: number, node: string, item: string = ''): string {
    const e: Record<string, Object> = { 'seq': seq, 'node': node, 'e': 'press', 'item': item };
    return JSON.stringify(e);
  }

  static open(seq: number, node: string, open: boolean): string {
    const e: Record<string, Object> = { 'seq': seq, 'node': node, 'e': 'open', 'open': open };
    return JSON.stringify(e);
  }

  static select(seq: number, node: string, keys: string[]): string {
    const e: Record<string, Object> = { 'seq': seq, 'node': node, 'e': 'select', 'keys': keys };
    return JSON.stringify(e);
  }

  static sort(seq: number, node: string, column: string, descending: boolean): string {
    const e: Record<string, Object> = { 'seq': seq, 'node': node, 'e': 'sort', 'column': column, 'descending': descending };
    return JSON.stringify(e);
  }

  static dismiss(seq: number, node: string): string {
    const e: Record<string, Object> = { 'seq': seq, 'node': node, 'e': 'dismiss' };
    return JSON.stringify(e);
  }

  static cell(seq: number, node: string, row: string, column: string, value: string): string {
    const e: Record<string, Object> = {
      'seq': seq, 'node': node, 'e': 'cell', 'row': row, 'column': column, 'value': value
    };
    return JSON.stringify(e);
  }

  static handle(seq: number, node: string, handle: string, phase: string, x: number, y: number): string {
    const e: Record<string, Object> = {
      'seq': seq, 'node': node, 'e': 'handle', 'handle': handle, 'phase': phase, 'x': x, 'y': y
    };
    return JSON.stringify(e);
  }

  static pointer(seq: number, node: string, phase: string, x: number, y: number, pxPerUnit: number): string {
    const e: Record<string, Object> = {
      'seq': seq, 'node': node, 'e': 'pointer', 'phase': phase, 'x': x, 'y': y,
      'px_per_unit': pxPerUnit, 'button': 0, 'mods': 0
    };
    return JSON.stringify(e);
  }

  static camera(seq: number, node: string, world: number[], pxPerUnit: number): string {
    const e: Record<string, Object> = { 'seq': seq, 'node': node, 'e': 'camera', 'world': world, 'px_per_unit': pxPerUnit };
    return JSON.stringify(e);
  }

  static file(seq: number, node: string, token: string, name: string, size: number): string {
    const e: Record<string, Object> = { 'seq': seq, 'node': node, 'e': 'file', 'token': token, 'name': name, 'size': size };
    return JSON.stringify(e);
  }

  static data(seq: number, name: string, data: Object): string {
    const e: Record<string, Object> = { 'seq': seq, 'node': 'root', 'e': 'data', 'name': name, 'data': data };
    return JSON.stringify(e);
  }
}
