/*
 * A screen drawn from its node table: one view per node kind (all 24 of
 * protocol v1; an unknown kind in a newer tree is drawn as nothing). The
 * layout kinds live here, the controls in Controls.ets, the outputs in
 * Output.ets, the graphic in GraphicView.ets.
 */
import { NodeBox, ScreenStore } from './ScreenStore';
import { Action, Option, UIEvent, bool, num, str } from './Protocol';
import {
  ButtonNode, ChoiceNode, FilePickNode, NumberNode, TextAreaNode, TextNode, ToggleNode,
} from './Controls';
import {
  CardNode, DocumentNode, LabelNode, NoticeNode, ProgressNode, TableNode, ValueNode, ViewportNode,
} from './Output';
import { GraphicNode } from './GraphicView';

/** A tone as a colour. */
export function toneColor(tone: string): ResourceColor {
  switch (tone) {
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

/** One node by its box (nothing while the node is not there yet). */
@ComponentV2
export struct NodeView {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Column() {
      if (this.box.node.kind === 'screen') {
        ScreenNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'split') {
        SplitNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'section') {
        SectionNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'stack') {
        StackNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'tabs') {
        TabsNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'list') {
        ListNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'divider') {
        Divider().margin({ top: 6, bottom: 6 })
      } else if (this.box.node.kind === 'dialog') {
        DialogNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'number') {
        NumberNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'choice') {
        ChoiceNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'toggle') {
        ToggleNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'text') {
        TextNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'text_area') {
        TextAreaNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'button') {
        ButtonNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'file_pick') {
        FilePickNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'label') {
        LabelNode({ box: this.box })
      } else if (this.box.node.kind === 'value') {
        ValueNode({ box: this.box })
      } else if (this.box.node.kind === 'notice') {
        NoticeNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'progress') {
        ProgressNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'table') {
        TableNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'card') {
        CardNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'document') {
        DocumentNode({ box: this.box })
      } else if (this.box.node.kind === 'graphic') {
        GraphicNode({ box: this.box, store: this.store })
      } else if (this.box.node.kind === 'viewport') {
        ViewportNode({ box: this.box })
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .opacity(this.box.node.enabled ? 1 : 0.45)
    .id(this.box.node.id)
  }
}

/** A screen in one line (the top panel): its root, not scrolling. */
@ComponentV2
export struct BarView {
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Row() {
      NodeView({ box: this.store.box(this.store.rootId), store: this.store })
    }
  }
}

/** The whole screen, scrolling. */
@ComponentV2
export struct ScreenView {
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Scroll() {
      Column() {
        NodeView({ box: this.store.box(this.store.rootId), store: this.store })
      }
      .padding(12)
      .alignItems(HorizontalAlign.Start)
    }
    .align(Alignment.Top)
    .width('100%')
    .height('100%')
    .scrollBar(BarState.Auto)
  }
}

@ComponentV2
struct ScreenNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Column({ space: 6 }) {
      if (str(this.box.node.p, 'title').length > 0 || this.box.node.actions().length > 0) {
        Row() {
          Text(str(this.box.node.p, 'title')).fontSize(22).fontWeight(FontWeight.Medium).layoutWeight(1)
          ForEach(this.box.node.actions(), (a: Action) => {
            Button(a.icon.length > 0 ? `${a.icon} ${a.title}` : a.title, { type: ButtonType.Normal })
              .backgroundColor(Color.Transparent)
              .fontColor('#3B82F6')
              .enabled(a.enabled)
              .onClick(() => this.store.press(this.box.node.id, a.id))
          }, (a: Action) => a.id)
        }
        .width('100%')
      }
      ForEach(this.box.node.children, (id: string) => {
        NodeView({ box: this.store.box(id), store: this.store })
      }, (id: string) => id)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}

/** Side and main beside each other where there is room, else one under the other. */
@ComponentV2
struct SplitNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local wide: boolean = false;

  build() {
    Flex({ direction: this.wide ? FlexDirection.Row : FlexDirection.Column }) {
      if (this.box.node.children.length > 0) {
        Column() {
          NodeView({ box: this.store.box(this.box.node.children[0]), store: this.store })
        }
        .width(this.wide ? 320 : '100%')
        .margin({ right: this.wide ? 12 : 0, bottom: this.wide ? 0 : 12 })
      }
      if (this.box.node.children.length > 1) {
        Column() {
          NodeView({ box: this.store.box(this.box.node.children[1]), store: this.store })
        }
        .flexGrow(1)
        .flexShrink(1)
      }
    }
    .width('100%')
    .onAreaChange((_old: Area, now: Area) => {
      this.wide = Number(now.width) > 760;
    })
  }
}

@ComponentV2
struct SectionNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local ownOpen: boolean | undefined = undefined;

  isOpen(): boolean {
    const p = this.box.node.p;
    if (!bool(p, 'collapsible')) {
      return true;
    }
    if (p['open'] !== undefined && p['open'] !== null) {
      return bool(p, 'open');
    }
    return this.ownOpen ?? bool(p, 'start_open', true);
  }

  build() {
    Column({ space: 4 }) {
      Row() {
        Text(this.box.node.label.toUpperCase())
          .fontSize(14)
          .fontWeight(FontWeight.Bold)
          .layoutWeight(1)
          .padding({ top: 4, bottom: 4 })
        if (bool(this.box.node.p, 'collapsible')) {
          Button(this.isOpen() ? '−' : '+', { type: ButtonType.Normal })
            .backgroundColor(Color.Transparent)
            .fontColor('#3B82F6')
            .onClick(() => {
              const p = this.box.node.p;
              if (p['open'] !== undefined && p['open'] !== null) {
                const open = !this.isOpen();
                this.store.send((seq: number) => UIEvent.open(seq, this.box.node.id, open));
              } else {
                this.ownOpen = !this.isOpen();
              }
            })
        }
      }
      .width('100%')
      if (this.isOpen()) {
        ForEach(this.box.node.children, (id: string) => {
          NodeView({ box: this.store.box(id), store: this.store })
        }, (id: string) => id)
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .margin({ top: 6, bottom: 6 })
  }
}

@ComponentV2
struct StackNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local areaW: number = 360;

  columns(): number {
    const min = num(this.box.node.p, 'min_column') ?? 160;
    return Math.max(1, Math.floor(this.areaW / min));
  }

  build() {
    Column() {
      if (str(this.box.node.p, 'axis') === 'row') {
        // (a row wraps where it does not fit)
        Flex({ wrap: bool(this.box.node.p, 'wrap') ? FlexWrap.Wrap : FlexWrap.NoWrap, alignItems: ItemAlign.Center }) {
          ForEach(this.box.node.children, (id: string) => {
            Column() {
              NodeView({ box: this.store.box(id), store: this.store })
            }
            .width('auto')
            .margin({ right: 8, bottom: 4 })
          }, (id: string) => id)
        }
        .width('100%')
      } else if (str(this.box.node.p, 'axis') === 'grid') {
        Flex({ wrap: FlexWrap.Wrap }) {
          ForEach(this.box.node.children, (id: string) => {
            Column() {
              NodeView({ box: this.store.box(id), store: this.store })
            }
            .width(`${Math.floor(100 / this.columns())}%`)
            .padding({ right: 6, bottom: 6 })
          }, (id: string) => id)
        }
        .width('100%')
      } else {
        Column({ space: bool(this.box.node.p, 'tight') ? 4 : 8 }) {
          ForEach(this.box.node.children, (id: string) => {
            NodeView({ box: this.store.box(id), store: this.store })
          }, (id: string) => id)
        }
        .width('100%')
        .alignItems(HorizontalAlign.Start)
      }
    }
    .width('100%')
    .onAreaChange((_old: Area, now: Area) => {
      this.areaW = Number(now.width);
    })
  }
}

@ComponentV2
struct TabsNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Column({ space: 8 }) {
      Scroll() {
        Row() {
          ForEach(this.box.node.options(), (o: Option) => {
            Column() {
              Text(o.title())
                .fontSize(15)
                .fontColor(o.key === str(this.box.node.p, 'value') ? '#3B82F6' : $r('sys.color.font_primary'))
                .padding({ left: 12, right: 12, top: 8, bottom: 8 })
              Divider()
                .strokeWidth(2)
                .color(o.key === str(this.box.node.p, 'value') ? '#3B82F6' : Color.Transparent)
            }
            .enabled(o.enabled)
            .onClick(() => {
              if (o.key !== str(this.box.node.p, 'value')) {
                this.store.change(this.box.node.id, o.key);
              }
            })
          }, (o: Option) => o.key)
        }
      }
      .scrollable(ScrollDirection.Horizontal)
      .scrollBar(BarState.Off)
      .width('100%')
      ForEach(this.box.node.children, (id: string) => {
        NodeView({ box: this.store.box(id), store: this.store })
      }, (id: string) => id)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
struct ListNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;

  build() {
    Column({ space: 6 }) {
      if (this.box.node.children.length === 0 && str(this.box.node.p, 'empty').length > 0) {
        Text(str(this.box.node.p, 'empty')).fontSize(13).fontColor($r('sys.color.font_secondary'))
      }
      ForEach(this.box.node.children, (id: string) => {
        NodeView({ box: this.store.box(id), store: this.store })
      }, (id: string) => id)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}

/** A dialog: a sheet over the screen while the node is there. */
@ComponentV2
struct DialogNode {
  @Param @Require box: NodeBox;
  @Param store: ScreenStore = ScreenStore.NONE;
  @Local shown: boolean = true;

  @Builder
  content() {
    Column({ space: 8 }) {
      if (this.box.node.label.length > 0) {
        Text(this.box.node.label).fontSize(18).fontWeight(FontWeight.Medium)
      }
      ForEach(this.box.node.children, (id: string) => {
        NodeView({ box: this.store.box(id), store: this.store })
      }, (id: string) => id)
      Row({ space: 8 }) {
        ForEach(this.box.node.actions(), (a: Action) => {
          Button(a.title)
            .enabled(a.enabled)
            .onClick(() => this.store.press(this.box.node.id, a.id))
        }, (a: Action) => a.id)
      }
      .justifyContent(FlexAlign.End)
      .width('100%')
    }
    .padding(16)
    .alignItems(HorizontalAlign.Start)
  }

  build() {
    Column()
      .width(0)
      .height(0)
      .bindSheet(this.shown, this.content(), {
        height: SheetSize.MEDIUM,
        dragBar: true,
        onDisappear: () => {
          this.shown = false;
          if (bool(this.box.node.p, 'dismissable', true)) {
            this.store.send((seq: number) => UIEvent.dismiss(seq, this.box.node.id));
          }
        },
      })
  }
}
