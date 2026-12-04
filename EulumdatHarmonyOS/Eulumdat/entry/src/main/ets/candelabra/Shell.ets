/*
 * The HarmonyOS app around the shared screens: the shell's part of every
 * effect (document picker and save dialog, reports, clipboard, toasts, kept
 * values) and what the app shows and keeps (each tool's screen, made when it
 * is first shown and kept while the app runs; Back goes over the tools). No
 * tool is written here: they are all shared screens.
 */
import cnd from 'libcandelabra_napi.so';
import { common, ConfigurationConstant } from '@kit.AbilityKit';
import { fileIo, picker } from '@kit.CoreFileKit';
import { pasteboard } from '@kit.BasicServicesKit';
import { preferences } from '@kit.ArkData';
import { ScreenStore, ShellHooks } from './ScreenStore';
import { ShellEffect, arr, bool, obj, str, strings } from './Protocol';

/** The languages the app speaks. */
export const LANGUAGES: string[] = ['en', 'de', 'fr', 'es', 'it', 'ru', 'pt-BR', 'zh'];

/** One tool of the catalogue. */
export class Tool {
  route: string = '';
  title: string = '';
  icon: string = '';
  group: string = '';
}

export class Group {
  id: string = '';
  title: string = '';
}

/** The environment a screen opens in (docs/ui-protocol.md). */
export function envJson(lang: string, dark: boolean, kept: Record<string, string>): string {
  const now = new Date();
  const month = `${now.getMonth() + 1}`.padStart(2, '0');
  const day = `${now.getDate()}`.padStart(2, '0');
  const e: Record<string, Object> = {
    'lang': lang,
    'dark': dark,
    'compact': true,
    'decimal_comma': (1.5).toLocaleString().indexOf(',') >= 0,
    'today': `${now.getFullYear()}-${month}-${day}`,
    'caps': [] as string[],
    'stored': kept,
  };
  return JSON.stringify(e);
}

export class Services {
  readonly context: common.UIAbilityContext;
  private prefs: preferences.Preferences;
  navigate: (route: string, link: string) => void = (_r: string, _l: string) => {};
  setTheme: (theme: string) => void = (_t: string) => {};
  setLanguage: (lang: string) => void = (_l: string) => {};

  constructor(context: common.UIAbilityContext) {
    this.context = context;
    // (opening an app's own preferences does not fail in practice; a failure leaves an empty store)
    let prefs: preferences.Preferences;
    try {
      prefs = preferences.getPreferencesSync(context, { name: 'candelabra.kept' });
    } catch (e) {
      prefs = preferences.getPreferencesSync(context, { name: 'candelabra.kept.fallback' });
    }
    this.prefs = prefs;
    ShellHooks.pick = (store: ScreenStore, node: string, accept: string[], multiple: boolean) => {
      this.pick(store, node, accept, multiple);
    };
  }

  /** The values kept between runs (the `store` effect). */
  kept(): Record<string, string> {
    let all: Record<string, Object> = {};
    try {
      all = this.prefs.getAllSync() as Record<string, Object>;
    } catch (e) {
      all = {};
    }
    const out: Record<string, string> = {};
    Object.keys(all).forEach((k: string) => {
      const v = all[k];
      if (typeof v === 'string') {
        out[k] = v as string;
      }
    });
    return out;
  }

  pick(store: ScreenStore, node: string, accept: string[], multiple: boolean): void {
    const options = new picker.DocumentSelectOptions();
    options.maxSelectNumber = multiple ? 20 : 1;
    const endings = accept.filter((a: string) => a.startsWith('.'));
    if (endings.length > 0) {
      options.fileSuffixFilters = [`(${endings.join(',')})|${endings.join(',')}`, '*'];
    }
    new picker.DocumentViewPicker(this.context).select(options).then((uris: string[]) => {
      uris.forEach((uri: string) => store.picked(node, uri));
    }).catch(() => {});
  }

  save(name: string, bytes: ArrayBuffer): void {
    const options = new picker.DocumentSaveOptions();
    options.newFileNames = [name];
    new picker.DocumentViewPicker(this.context).save(options).then((uris: string[]) => {
      if (uris.length === 0) {
        return;
      }
      try {
        const f = fileIo.openSync(uris[0], fileIo.OpenMode.WRITE_ONLY | fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC);
        fileIo.writeSync(f.fd, bytes);
        fileIo.closeSync(f);
      } catch (e) {
        this.toast(`${name}: not saved`);
      }
    }).catch(() => {});
  }

  /** The page's UI context (toasts). */
  ui: UIContext | undefined = undefined;

  toast(text: string): void {
    try {
      this.ui?.getPromptAction().showToast({ message: text, duration: 3000 });
    } catch (e) {
      // (a toast that cannot be shown is only a remark not seen)
    }
  }

  handle(store: ScreenStore, effect: ShellEffect): void {
    const f = effect.fields;
    switch (effect.fx) {
      case 'open_file':
        this.pick(store, str(f, 'node').length > 0 ? str(f, 'node') : 'root', strings(f, 'accept'), bool(f, 'multiple'));
        break;
      case 'save_file':
      case 'share': {
        // (sharing is saving here, as on a desktop)
        const resource = str(f, 'resource');
        const bytes = str(f, 'mime') === 'image/png' ? (store.png(resource, 2) ?? store.bytes(resource)) : store.bytes(resource);
        if (bytes !== undefined) {
          this.save(str(f, 'name'), bytes);
        }
        break;
      }
      case 'report':
        this.report(store, str(f, 'typst'), str(f, 'name'));
        break;
      case 'copy_text':
        try {
          pasteboard.getSystemPasteboard().setDataSync(pasteboard.createData(pasteboard.MIMETYPE_TEXT_PLAIN, str(f, 'text')));
        } catch (e) {
          this.toast(str(f, 'text'));
        }
        break;
      case 'open_url':
        this.context.openLink(str(f, 'url')).catch(() => this.toast(str(f, 'url')));
        break;
      case 'toast':
        this.toast(str(f, 'text'));
        break;
      case 'store': {
        const key = str(f, 'key');
        try {
          if (f['value'] === undefined || f['value'] === null) {
            this.prefs.deleteSync(key);
          } else {
            this.prefs.putSync(key, str(f, 'value'));
          }
          this.prefs.flushSync();
        } catch (e) {
          // (a value not kept is only missing at the next start)
        }
        break;
      }
      case 'navigate': {
        const link = arr(f, 'link').map((pair: Object) => {
          const kv = pair as Object[];
          return `${kv[0]}=${kv[1]}`;
        }).join('&');
        this.navigate(str(f, 'route'), link);
        break;
      }
      case 'intent': {
        const arg = obj(f, 'arg');
        if (effect.intent() === 'set_theme') {
          this.setTheme(str(arg, 'theme'));
        } else if (effect.intent() === 'set_language') {
          this.setLanguage(str(arg, 'lang'));
        }
        break;
      }
      default:
        // set_link: no address bar here
        break;
    }
  }

  /** A PDF made from the Typst source (in Rust, on a worker thread); the screen is told when it is done. */
  private report(store: ScreenStore, typst: string, name: string): void {
    cnd.report(store.screen, typst).then((pdf: ArrayBuffer) => {
      store.apply(cnd.reportDone(store.screen, true, ''));
      this.save(name, pdf);
    }).catch((e: Error) => {
      store.apply(cnd.reportDone(store.screen, false, e.message));
    });
  }
}

/**
 * What the app shows and keeps: each tool's screen (made when it is first
 * shown, kept while the app runs, as the other shells do), where Back goes.
 */
@ObservedV2
export class AppState {
  @Trace route: string;
  private history: string[] = [];
  private stores: Map<string, ScreenStore> = new Map();
  /** Links waiting for their tool's screen to be made. */
  private links: Map<string, string> = new Map();
  private env: string = '';
  private services: Services;

  constructor(services: Services, start: string) {
    this.services = services;
    this.route = start;
  }

  /** Show a tool; a link makes its screen anew in that state. */
  go(to: string, link: string = ''): void {
    if (link.length > 0) {
      this.links.set(to, link);
      const old = this.stores.get(to);
      if (old !== undefined) {
        old.close();
        this.stores.delete(to);
      }
    }
    if (to === this.route) {
      return;
    }
    this.history.push(this.route);
    if (this.history.length > 50) {
      this.history.shift();
    }
    this.route = to;
  }

  /** Back to the tool before; false when there is none. */
  back(): boolean {
    const before = this.history.pop();
    if (before === undefined) {
      return false;
    }
    this.route = before;
    return true;
  }

  setEnv(next: string): void {
    if (next === this.env) {
      return;
    }
    const first = this.env.length === 0;
    this.env = next;
    if (!first) {
      this.stores.forEach((s: ScreenStore) => s.setEnv(next));
    }
  }

  /** A tool's screen (made when first asked for). */
  store(of: string): ScreenStore {
    const known = this.stores.get(of);
    if (known !== undefined) {
      return known;
    }
    const made = ScreenStore.open(of, this.env, this.links.get(of) ?? '', this.services.context);
    this.links.delete(of);
    made.onEffect = (s: ScreenStore, e: ShellEffect) => this.services.handle(s, e);
    if (made !== ScreenStore.NONE) {
      this.stores.set(of, made);
    }
    return made;
  }
}

/** The app's appearance: the system's, or the one the top panel chose. */
export function applyTheme(context: common.UIAbilityContext, theme: string): void {
  const mode = theme === 'dark' ? ConfigurationConstant.ColorMode.COLOR_MODE_DARK :
    theme === 'light' ? ConfigurationConstant.ColorMode.COLOR_MODE_LIGHT :
      ConfigurationConstant.ColorMode.COLOR_MODE_NOT_SET;
  try {
    context.getApplicationContext().setColorMode(mode);
  } catch (e) {
    // (the system's appearance stays)
  }
}

/** The catalogue's tools and groups. */
export function catalogOf(env: string): Tool[] {
  const text = cnd.catalog(env, false);
  if (text === undefined || text.length === 0) {
    return [];
  }
  const j = JSON.parse(text) as Record<string, Object>;
  return arr(j, 'tools').map((o: Object) => {
    const r = o as Record<string, Object>;
    const t = new Tool();
    t.route = str(r, 'route');
    t.title = str(r, 'title');
    t.icon = str(r, 'icon');
    t.group = str(r, 'group');
    return t;
  });
}

export function groupsOf(env: string): Group[] {
  const text = cnd.catalog(env, false);
  if (text === undefined || text.length === 0) {
    return [];
  }
  const j = JSON.parse(text) as Record<string, Object>;
  return arr(j, 'groups').map((o: Object) => {
    const r = o as Record<string, Object>;
    const g = new Group();
    g.id = str(r, 'id');
    g.title = str(r, 'title');
    return g;
  });
}
