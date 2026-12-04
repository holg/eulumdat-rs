/*
 * The controls of protocol v1. A control shows the user's own input while
 * they are at it (a focused field, a held slider) and the node again after
 * that; numbers are never formatted or parsed here (Rust does: decimal comma
 * or point).
 */
import { NodeBox, ScreenStore, ShellHooks } from './ScreenStore';
import { Option, bool, num, objects, str, strings } from './Protocol';

/** "#rrggbb" or "#rrggbbaa" as a colour ("#aarrggbb" in ArkUI); undefined when none. */
export function colorOf(text: string): ResourceColor | undefined {
  if (!text.startsWith('#')) {
    return undefined;
  }
  const hex = text.substring(1);
  if (hex.length === 6) {
    return `#${hex}`;
  }
  if (hex.length === 8) {
    return `#${hex.substring(6, 8)}${hex.substring(0, 6)}`;
  }
  return undefined;
}

/** A field: what is typed stays while it has the focus; it goes on submit or when left. */
@ComponentV2
struct Field {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Param textKey: string = 'text';
  @Param numeric: boolean = false;
  @Local draft: string | undefined = undefined;
  private sent: string | undefined = undefined;
  private timer: number = -1;

  shown(): string {
    return str(this.box.node.p, this.textKey);
  }

  commit(): void {
    const d = this.draft;
    if (d !== undefined && d !== this.shown() && d !== this.sent) {
      this.sent = d;
      this.store.change(this.box.node.id, d);
    }
  }

  build() {
    Column() {
      Row({ space: 6 }) {
        TextInput({ text: this.draft ?? this.shown(), placeholder: str(this.box.node.p, 'placeholder') })
          .layoutWeight(1)
          .type(InputType.Normal)
          .enterKeyType(EnterKeyType.Done)
          .onChange((value: string) => {
            this.draft = value;
            if (!this.numeric && bool(this.box.node.p, 'live')) {
              clearTimeout(this.timer);
              this.timer = setTimeout(() => this.commit(), num(this.box.node.p, 'debounce_ms') ?? 400);
            }
          })
          .onSubmit(() => this.commit())
          .onEditChange((editing: boolean) => {
            if (!editing) {
              this.commit();
              this.draft = undefined;
              this.sent = undefined;
            }
          })
        if (str(this.box.node.p, 'unit').length > 0) {
          Text(str(this.box.node.p, 'unit')).fontColor($r('sys.color.font_secondary'))
        }
      }
      .width('100%')
      if (str(this.box.node.p, 'error').length > 0) {
        Text(str(this.box.node.p, 'error')).fontSize(12).fontColor('#D32F2F')
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}

/** A control's name over it (inside a grid) or beside it. */
@ComponentV2
struct Named {
  @Param label: string = '';
  @BuilderParam content: () => void;

  build() {
    Column({ space: 2 }) {
      if (this.label.length > 0) {
        Text(this.label).fontSize(13).fontColor($r('sys.color.font_secondary'))
      }
      this.content()
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
export struct NumberNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local held: number | undefined = undefined;

  readout(): string {
    const unit = str(this.box.node.p, 'unit');
    const text = str(this.box.node.p, 'text');
    return unit.length > 0 ? `${text} ${unit}` : text;
  }

  build() {
    Column() {
      if (str(this.box.node.p, 'widget') === 'slider') {
        Row() {
          Text(this.box.node.label).layoutWeight(1)
          Text(this.readout())
        }
        .width('100%')
        Slider({
          value: this.held ?? num(this.box.node.p, 'value') ?? 0,
          min: num(this.box.node.p, 'min') ?? 0,
          max: num(this.box.node.p, 'max') ?? 1,
          step: num(this.box.node.p, 'step') ?? (((num(this.box.node.p, 'max') ?? 1) - (num(this.box.node.p, 'min') ?? 0)) / 1000),
          style: SliderStyle.OutSet,
        })
          .width('100%')
          .onChange((value: number, mode: SliderChangeMode) => {
            if (mode === SliderChangeMode.Begin || mode === SliderChangeMode.Moving) {
              this.held = value;
              if (bool(this.box.node.p, 'live')) {
                this.store.change(this.box.node.id, value, true);
              }
            } else {
              this.store.change(this.box.node.id, value);
              this.held = undefined;
            }
          })
      } else if (str(this.box.node.p, 'widget') === 'stepper') {
        Named({ label: this.box.node.label }) {
          Row({ space: 10 }) {
            Button('−')
              .onClick(() => {
                const v = (num(this.box.node.p, 'value') ?? 0) - (num(this.box.node.p, 'step') ?? 1);
                this.store.change(this.box.node.id, Math.max(v, num(this.box.node.p, 'min') ?? v));
              })
            Text(this.readout())
            Button('+')
              .onClick(() => {
                const v = (num(this.box.node.p, 'value') ?? 0) + (num(this.box.node.p, 'step') ?? 1);
                this.store.change(this.box.node.id, Math.min(v, num(this.box.node.p, 'max') ?? v));
              })
          }
        }
      } else {
        Named({ label: this.box.node.label }) {
          Field({ box: this.box, store: this.store, textKey: 'text', numeric: true })
        }
      }
    }
    .width('100%')
  }
}

@ComponentV2
export struct TextNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Named({ label: this.box.node.label }) {
      Field({ box: this.box, store: this.store, textKey: 'value', numeric: false })
    }
  }
}

@ComponentV2
export struct TextAreaNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local draft: string | undefined = undefined;
  private timer: number = -1;

  build() {
    Column({ space: 4 }) {
      if (this.box.node.label.length > 0) {
        Text(this.box.node.label).fontSize(13).fontColor($r('sys.color.font_secondary'))
      }
      TextArea({ text: this.draft ?? str(this.box.node.p, 'text'), placeholder: str(this.box.node.p, 'placeholder') })
        .width('100%')
        .height(Math.min(Math.max(num(this.box.node.p, 'rows') ?? 6, 2), 40) * 22 + 16)
        .fontFamily(bool(this.box.node.p, 'mono') ? 'monospace' : 'sans-serif')
        .onChange((value: string) => {
          this.draft = value;
          clearTimeout(this.timer);
          this.timer = setTimeout(() => {
            this.store.change(this.box.node.id, value);
          }, num(this.box.node.p, 'debounce_ms') ?? 400);
        })
        .onEditChange((editing: boolean) => {
          if (!editing) {
            this.draft = undefined;
          }
        })
      ForEach(objects(this.box.node.p, 'diagnostics'), (d: Record<string, Object>) => {
        Text(`${num(d, 'line') ?? 0}: ${str(d, 'message')}`)
          .fontSize(12)
          .fontColor(str(d, 'level') === 'error' ? '#D32F2F' : $r('sys.color.font_secondary'))
      }, (d: Record<string, Object>) => `${num(d, 'line') ?? 0}:${str(d, 'message')}`)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
export struct ToggleNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Row({ space: 8 }) {
      Toggle({
        type: str(this.box.node.p, 'widget') === 'switch' ? ToggleType.Switch : ToggleType.Checkbox,
        isOn: bool(this.box.node.p, 'value'),
      })
        .enabled(this.box.node.enabled)
        .onChange((on: boolean) => {
          if (on !== bool(this.box.node.p, 'value')) {
            this.store.change(this.box.node.id, on);
          }
        })
      Text(this.box.node.label).layoutWeight(1)
    }
    .width('100%')
  }
}

@ComponentV2
export struct ChoiceNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  multi(): boolean {
    return bool(this.box.node.p, 'multi');
  }

  chosen(key: string): boolean {
    return this.multi() ? strings(this.box.node.p, 'values').indexOf(key) >= 0 : key === str(this.box.node.p, 'value');
  }

  pick(key: string): void {
    if (this.multi()) {
      const values = strings(this.box.node.p, 'values');
      const next = values.indexOf(key) >= 0 ? values.filter((v: string) => v !== key) : values.concat([key]);
      this.store.change(this.box.node.id, next);
    } else if (key !== str(this.box.node.p, 'value')) {
      this.store.change(this.box.node.id, key);
    }
  }

  widget(): string {
    const w = str(this.box.node.p, 'widget');
    return this.multi() && (w === 'menu' || w === '') ? 'chips' : w;
  }

  menuOptions(): SelectOption[] {
    return this.box.node.options().map((o: Option) => {
      const s: SelectOption = { value: o.group.length > 0 ? `${o.title()} · ${o.group}` : o.title() };
      return s;
    });
  }

  build() {
    Named({ label: this.box.node.label }) {
      if (this.widget() === 'segmented' || this.widget() === 'chips') {
        Flex({ wrap: FlexWrap.Wrap }) {
          ForEach(this.box.node.options(), (o: Option) => {
            Button({ type: ButtonType.Capsule }) {
              Row({ space: 6 }) {
                if (colorOf(o.color) !== undefined) {
                  Circle({ width: 12, height: 12 }).fill(colorOf(o.color))
                }
                Text(o.title()).fontColor(this.chosen(o.key) ? '#7F1D1D' : $r('sys.color.font_primary'))
              }
              .padding({ left: 12, right: 12 })
            }
            .height(36)
            .backgroundColor(this.chosen(o.key) ? '#FDE2E2' : $r('sys.color.comp_background_secondary'))
            .enabled(this.box.node.enabled && o.enabled)
            .margin({ right: 6, bottom: 6 })
            .onClick(() => this.pick(o.key))
          }, (o: Option) => o.key)
        }
        .width('100%')
      } else if (this.widget() === 'radio') {
        Column() {
          ForEach(this.box.node.options(), (o: Option) => {
            Row({ space: 6 }) {
              Radio({ value: o.key, group: this.box.node.id })
                .checked(this.chosen(o.key))
                .enabled(this.box.node.enabled && o.enabled)
                .onChange((on: boolean) => {
                  if (on) {
                    this.pick(o.key);
                  }
                })
              Text(o.title())
            }
          }, (o: Option) => o.key)
        }
        .alignItems(HorizontalAlign.Start)
      } else {
        Select(this.menuOptions())
          .selected(this.box.node.options().findIndex((o: Option) => o.key === str(this.box.node.p, 'value')))
          .value(this.box.node.options().find((o: Option) => o.key === str(this.box.node.p, 'value'))?.title() ?? str(this.box.node.p, 'value'))
          .enabled(this.box.node.enabled)
          .onSelect((index: number) => {
            const o = this.box.node.options()[index];
            if (o !== undefined) {
              this.pick(o.key);
            }
          })
      }
    }
  }
}

@ComponentV2
export struct ButtonNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local asking: boolean = false;

  title(): string {
    const icon = str(this.box.node.p, 'icon');
    const title = str(this.box.node.p, 'title');
    return icon.length > 0 ? `${icon} ${title}` : title;
  }

  style(): string {
    return this.asking ? 'danger' : str(this.box.node.p, 'style');
  }

  /** The menu's items, each group's name before its first item. */
  items(): MenuElement[] {
    const out: MenuElement[] = [];
    let group = '';
    for (const o of this.box.node.menu()) {
      if (o.group.length > 0 && o.group !== group) {
        out.push({ value: `— ${o.group} —`, action: () => {}, enabled: false });
      }
      group = o.group;
      const key = o.key;
      out.push({ value: o.title(), action: () => this.store.press(this.box.node.id, key), enabled: o.enabled });
    }
    return out;
  }

  press(): void {
    const confirm = str(this.box.node.p, 'confirm');
    if (confirm.length > 0 && !this.asking) {
      this.asking = true;
      setTimeout(() => {
        this.asking = false;
      }, 4000);
      return;
    }
    this.asking = false;
    this.store.press(this.box.node.id);
  }

  build() {
    Column() {
      if (this.box.node.menu().length > 0) {
        Button(`${this.title()} ▾`, { type: ButtonType.Capsule })
          .fontColor('#3B82F6')
          .backgroundColor($r('sys.color.comp_background_secondary'))
          .enabled(this.box.node.enabled)
          .bindMenu(this.items())
      } else {
        Button(this.asking ? str(this.box.node.p, 'confirm') : this.title(),
          { type: this.style() === 'link' || this.style() === 'plain' ? ButtonType.Normal : ButtonType.Capsule })
          .fontColor(this.style() === 'primary' || this.style() === 'danger' ? Color.White : '#3B82F6')
          .backgroundColor(this.style() === 'primary' ? '#3B82F6' : this.style() === 'danger' ? '#D32F2F' :
            this.style() === 'link' || this.style() === 'plain' ? Color.Transparent : $r('sys.color.comp_background_secondary'))
          .enabled(this.box.node.enabled)
          .onClick(() => this.press())
      }
    }
  }
}

@ComponentV2
export struct FilePickNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Button(`📂 ${str(this.box.node.p, 'title').length > 0 ? str(this.box.node.p, 'title') : this.box.node.label}`,
      { type: ButtonType.Capsule })
      .fontColor('#3B82F6')
      .backgroundColor($r('sys.color.comp_background_secondary'))
      .enabled(this.box.node.enabled)
      .onClick(() => ShellHooks.pick(this.store, this.box.node.id, strings(this.box.node.p, 'accept'), bool(this.box.node.p, 'multiple')))
  }
}
