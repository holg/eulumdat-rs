/*
 * The output kinds of protocol v1: texts, values, notices, progress, tables,
 * cards, documents and engine views.
 */
import { NodeBox, ScreenStore, THEME } from './ScreenStore';
import { Action, ResRef, UIEvent, bool, num, obj, objects, str, strings } from './Protocol';

/** The tone's colour (as NodeView's, kept here to spare an import cycle). */
function tone(t: string): ResourceColor {
  switch (t) {
    case 'muted':
      return $r('sys.color.font_secondary');
    case 'accent':
      return '#3B82F6';
    case 'good':
      return '#2E7D32';
    case 'warning':
      return '#B26A00';
    case 'error':
      return '#D32F2F';
    default:
      return $r('sys.color.font_primary');
  }
}

/** The colour of text in pictures drawn by Rust (their text names no colour). */
export function inkOf(dark: boolean): string {
  return dark ? '#e5e7eb' : '#1e293b';
}

@ComponentV2
export struct LabelNode {
  @Param @Require box: NodeBox;

  fontSizeOf(): number {
    switch (str(this.box.node.p, 'style')) {
      case 'title':
        return 22;
      case 'heading':
        return 17;
      case 'caption':
      case 'mono':
        return 13;
      default:
        return 15;
    }
  }

  build() {
    Text(str(this.box.node.p, 'text'))
      .fontSize(this.fontSizeOf())
      .fontWeight(str(this.box.node.p, 'style') === 'heading' || str(this.box.node.p, 'style') === 'title' ?
        FontWeight.Medium : FontWeight.Normal)
      .fontFamily(str(this.box.node.p, 'style') === 'mono' ? 'monospace' : 'sans-serif')
      .fontColor(str(this.box.node.p, 'style') === 'caption' && this.box.node.tone.length === 0 ?
        $r('sys.color.font_secondary') : tone(this.box.node.tone))
      .padding({ top: 2, bottom: 2 })
  }
}

@ComponentV2
export struct ValueNode {
  @Param @Require box: NodeBox;

  shown(): string {
    const unit = str(this.box.node.p, 'unit');
    const text = str(this.box.node.p, 'text');
    return unit.length > 0 ? `${text} ${unit}` : text;
  }

  build() {
    Column() {
      if (str(this.box.node.p, 'style') === 'big') {
        Text(this.box.node.label).fontSize(13).fontColor($r('sys.color.font_secondary'))
        Text(this.shown()).fontSize(34).fontColor(tone(this.box.node.tone))
        if (str(this.box.node.p, 'detail').length > 0) {
          Text(str(this.box.node.p, 'detail')).fontSize(13)
        }
      } else if (str(this.box.node.p, 'style') === 'card') {
        Column({ space: 2 }) {
          Text(this.box.node.label).fontSize(13).fontColor($r('sys.color.font_secondary'))
          Text(this.shown()).fontSize(17).fontWeight(FontWeight.Medium).fontColor(tone(this.box.node.tone))
          if (str(this.box.node.p, 'detail').length > 0) {
            Text(str(this.box.node.p, 'detail')).fontSize(12)
          }
        }
        .alignItems(HorizontalAlign.Start)
        .padding(10)
        .borderRadius(10)
        .backgroundColor($r('sys.color.comp_background_secondary'))
      } else {
        Row() {
          Text(this.box.node.label).fontSize(15).layoutWeight(1)
          Column() {
            Text(this.shown()).fontSize(15).fontWeight(FontWeight.Medium).fontColor(tone(this.box.node.tone))
            if (str(this.box.node.p, 'detail').length > 0) {
              Text(str(this.box.node.p, 'detail')).fontSize(12)
            }
          }
          .alignItems(HorizontalAlign.End)
        }
        .width('100%')
      }
    }
    .alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
export struct NoticeNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Column({ space: 4 }) {
      if (this.box.node.label.length > 0) {
        Text(this.box.node.label).fontWeight(FontWeight.Medium).fontColor(tone(this.box.node.tone))
      }
      Text(str(this.box.node.p, 'text')).fontSize(15)
      if (this.box.node.actions().length > 0) {
        Row({ space: 6 }) {
          ForEach(this.box.node.actions(), (a: Action) => {
            Button(a.title, { type: ButtonType.Normal })
              .backgroundColor(Color.Transparent)
              .fontColor('#3B82F6')
              .enabled(a.enabled)
              .onClick(() => this.store.press(this.box.node.id, a.id))
          }, (a: Action) => a.id)
        }
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .padding(10)
    .borderRadius(8)
    .borderWidth(1)
    .borderColor(tone(this.box.node.tone))
  }
}

@ComponentV2
export struct ProgressNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Column({ space: 4 }) {
      Row() {
        Text(str(this.box.node.p, 'text').length > 0 ? str(this.box.node.p, 'text') : this.box.node.label)
          .fontSize(13)
          .layoutWeight(1)
        if (bool(this.box.node.p, 'cancellable')) {
          Button('✕', { type: ButtonType.Normal })
            .backgroundColor(Color.Transparent)
            .fontColor('#3B82F6')
            .onClick(() => this.store.press(this.box.node.id))
        }
      }
      .width('100%')
      if (num(this.box.node.p, 'fraction') !== undefined) {
        Progress({ value: (num(this.box.node.p, 'fraction') ?? 0) * 100, total: 100, type: ProgressType.Linear })
          .width('100%')
      } else {
        LoadingProgress().width(28).height(28)
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}

/** An editable cell: what is typed stays while it has the focus; it goes on Enter or when left. */
@ComponentV2
struct CellField {
  @Param store: ScreenStore = ScreenStore.NONE;
  @Param table: string = '';
  @Param row: string = '';
  @Param column: string = '';
  @Param text: string = '';
  @Local draft: string | undefined = undefined;
  private sent: string | undefined = undefined;

  commit(): void {
    const d = this.draft;
    if (d !== undefined && d !== this.text && d !== this.sent) {
      this.sent = d;
      this.store.send((seq: number) => UIEvent.cell(seq, this.table, this.row, this.column, d));
    }
  }

  build() {
    TextInput({ text: this.draft ?? this.text })
      .width(110)
      .height(36)
      .fontSize(13)
      .textAlign(TextAlign.End)
      .enterKeyType(EnterKeyType.Next)
      .onChange((value: string) => {
        this.draft = value;
      })
      .onSubmit(() => this.commit())
      .onEditChange((editing: boolean) => {
        if (!editing) {
          this.commit();
          this.draft = undefined;
          this.sent = undefined;
        }
      })
  }
}

@ComponentV2
export struct TableNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  columns(): Record<string, Object>[] {
    return objects(this.box.node.p, 'columns');
  }

  rows(): Record<string, Object>[] {
    return objects(this.box.node.p, 'rows');
  }

  mark(key: string): string {
    if (str(this.box.node.p, 'sort') !== key) {
      return '';
    }
    return bool(this.box.node.p, 'descending') ? ' ▼' : ' ▲';
  }

  build() {
    Column() {
      if (this.rows().length === 0 && str(this.box.node.p, 'empty').length > 0) {
        Text(str(this.box.node.p, 'empty')).fontSize(13).fontColor($r('sys.color.font_secondary'))
      } else {
        Scroll() {
          Column() {
            // (a table of pairs without names has no heading row)
            if (this.columns().some((c: Record<string, Object>) => str(c, 'title').length > 0)) {
              Row() {
                ForEach(this.columns(), (c: Record<string, Object>) => {
                  Text(str(c, 'title') + this.mark(str(c, 'key')))
                    .width(120)
                    .fontSize(13)
                    .fontWeight(FontWeight.Medium)
                    .textAlign(str(c, 'align') === 'end' ? TextAlign.End : TextAlign.Start)
                    .padding({ left: 4, right: 4, top: 6, bottom: 6 })
                    .onClick(() => {
                      if (bool(c, 'sortable')) {
                        const key = str(c, 'key');
                        const descending = str(this.box.node.p, 'sort') === key ? !bool(this.box.node.p, 'descending') : false;
                        this.store.send((seq: number) => UIEvent.sort(seq, this.box.node.id, key, descending));
                      }
                    })
                }, (c: Record<string, Object>) => str(c, 'key'))
              }
            }
            ForEach(this.rows(), (r: Record<string, Object>) => {
              Row() {
                ForEach(this.columns(), (c: Record<string, Object>, i: number) => {
                  if (bool(c, 'editable')) {
                    CellField({
                      store: this.store, table: this.box.node.id, row: str(r, 'key'), column: str(c, 'key'),
                      text: strings(r, 'cells')[i] ?? '',
                    })
                      .width(120)
                      .padding({ left: 4, right: 4 })
                  } else {
                    Text(strings(r, 'cells')[i] ?? '')
                      .width(120)
                      .fontSize(13)
                      .fontColor(tone(str(r, 'tone')))
                      .textAlign(str(c, 'align') === 'end' || bool(c, 'numeric') ? TextAlign.End : TextAlign.Start)
                      .padding({ left: 4, right: 4, top: 4, bottom: 4 })
                  }
                }, (c: Record<string, Object>) => str(c, 'key'))
              }
              .backgroundColor(strings(this.box.node.p, 'selection').indexOf(str(r, 'key')) >= 0 ? '#DBEAFE' : Color.Transparent)
              .onClick(() => {
                if (bool(this.box.node.p, 'selectable')) {
                  const key = str(r, 'key');
                  this.store.send((seq: number) => UIEvent.select(seq, this.box.node.id, [key]));
                }
              })
            }, (r: Record<string, Object>) => `${str(r, 'key')}:${strings(r, 'cells').join('|')}:${str(r, 'tone')}`)
          }
          .alignItems(HorizontalAlign.Start)
        }
        .scrollable(ScrollDirection.Horizontal)
        .scrollBar(BarState.Auto)
        .width('100%')
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
export struct CardNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local areaW: number = 0;

  picture(): PixelMap | undefined {
    const res = ResRef.of(obj(this.box.node.p, 'picture'));
    if (res === undefined || this.areaW <= 0) {
      return undefined;
    }
    if (str(this.box.node.p, 'picture_kind') === 'image') {
      return this.store.picture(res);
    }
    return this.store.drawnSvg(res, this.getUIContext().vp2px(this.areaW), this.getUIContext().vp2px(this.areaW * 9 / 16), inkOf(THEME.dark));
  }

  build() {
    Column({ space: 4 }) {
      if (ResRef.of(obj(this.box.node.p, 'picture')) !== undefined && this.picture() !== undefined) {
        Image(this.picture())
          .width('100%')
          .aspectRatio(16 / 9)
          .objectFit(ImageFit.Contain)
      }
      Row({ space: 6 }) {
        if (str(this.box.node.p, 'icon').length > 0) {
          Text(str(this.box.node.p, 'icon'))
        }
        Text(str(this.box.node.p, 'title')).fontSize(15).fontWeight(FontWeight.Medium).layoutWeight(1)
        if (str(this.box.node.p, 'badge').length > 0) {
          Text(str(this.box.node.p, 'badge')).fontSize(12)
        }
      }
      .width('100%')
      if (str(this.box.node.p, 'subtitle').length > 0) {
        Text(str(this.box.node.p, 'subtitle')).fontSize(13).fontColor($r('sys.color.font_secondary'))
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .padding(10)
    .borderRadius(10)
    .backgroundColor($r('sys.color.comp_background_secondary'))
    .onAreaChange((_old: Area, now: Area) => {
      this.areaW = Number(now.width) - 20;
    })
    .onClick(() => this.store.press(this.box.node.id))
  }
}

@ComponentV2
export struct DocumentNode {
  @Param @Require box: NodeBox;

  build() {
    Text(`📄 ${str(this.box.node.p, 'name')}`).fontSize(15)
  }
}

/** A view drawn by an engine of its own: not on this platform yet (the parity page says so). */
@ComponentV2
export struct ViewportNode {
  @Param @Require box: NodeBox;

  build() {
    Text(`[${str(this.box.node.p, 'engine')}]`).fontSize(13).fontColor($r('sys.color.font_secondary')).padding(8)
  }
}
