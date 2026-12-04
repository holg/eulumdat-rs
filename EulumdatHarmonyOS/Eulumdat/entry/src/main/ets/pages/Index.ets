/*
 * Candelabra on HarmonyOS: the shared screens of the Rust app core, drawn by
 * the ArkUI renderer (../candelabra). The tools come from the catalogue (a side
 * bar), the top panel is the shared `app-bar` screen, Back goes over the tools.
 */
import cnd from 'libcandelabra_napi.so';
import { common } from '@kit.AbilityKit';
import { i18n } from '@kit.LocalizationKit';
import { BarView, ScreenView } from '../candelabra/NodeView';
import { ScreenStore, THEME } from '../candelabra/ScreenStore';
import { AppState, Group, LANGUAGES, Services, Tool, applyTheme, catalogOf, envJson, groupsOf } from '../candelabra/Shell';

/** The system's language as one the app speaks. */
function systemLanguage(): string {
  const l = i18n.System.getSystemLanguage().split('-')[0];
  if (l === 'pt') {
    return 'pt-BR';
  }
  return LANGUAGES.indexOf(l) >= 0 ? l : 'en';
}

@Entry
@ComponentV2
struct Index {
  @Local app: AppState | undefined = undefined;
  @Local tools: Tool[] = [];
  @Local groups: Group[] = [];
  @Local side: boolean = false;
  @Local lang: string = 'en';
  private services: Services | undefined = undefined;
  private bar: ScreenStore = ScreenStore.NONE;

  env(): string {
    return envJson(this.lang, THEME.dark, this.services !== undefined ? this.services.kept() : {});
  }

  aboutToAppear(): void {
    const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
    const services = new Services(context);
    services.ui = this.getUIContext();
    this.services = services;
    const kept = services.kept();
    this.lang = LANGUAGES.indexOf(kept['language'] ?? '') >= 0 ? (kept['language'] ?? 'en') : systemLanguage();
    applyTheme(context, kept['theme'] ?? '');
    cnd.useProjectFolder(`${context.filesDir}/projects`, this.lang);
    cnd.setLanguage(this.lang);
    const app = new AppState(services, kept['welcome_at_start'] === '0' ? 'overview' : 'welcome');
    app.setEnv(this.env());
    this.app = app;
    this.bar = app.store('app-bar');
    this.tools = catalogOf(this.env());
    this.groups = groupsOf(this.env());
    services.navigate = (route: string, link: string) => app.go(route, link);
    services.setTheme = (theme: string) => applyTheme(context, theme);
    services.setLanguage = (lang: string) => {
      if (LANGUAGES.indexOf(lang) >= 0) {
        this.lang = lang;
        cnd.setLanguage(lang);
        app.setEnv(this.env());
        this.tools = catalogOf(this.env());
        this.groups = groupsOf(this.env());
      }
    };
  }

  onBackPress(): boolean {
    return this.app !== undefined && this.app.back();
  }

  @Builder
  toolList() {
    Column() {
      Text('Candelabra').fontSize(22).fontWeight(FontWeight.Medium).padding(12)
      List() {
        ForEach(this.groups, (g: Group) => {
          ListItemGroup({ header: this.groupHeader(g.title) }) {
            ForEach(this.tools.filter((t: Tool) => t.group === g.id), (t: Tool) => {
              ListItem() {
                Text(`${t.icon} ${t.title}`)
                  .fontSize(16)
                  .padding({ left: 12, top: 10, bottom: 10 })
                  .width('100%')
                  .backgroundColor(this.app !== undefined && this.app.route === t.route ? '#DBEAFE' : Color.Transparent)
                  .onClick(() => {
                    this.app?.go(t.route);
                    this.side = false;
                  })
              }
            }, (t: Tool) => t.route)
          }
        }, (g: Group) => g.id)
      }
      .layoutWeight(1)
    }
    .height('100%')
    .backgroundColor($r('sys.color.background_primary'))
  }

  @Builder
  groupHeader(title: string) {
    Text(title).fontSize(14).fontWeight(FontWeight.Bold).padding({ left: 12, top: 12, bottom: 4 })
  }

  build() {
    SideBarContainer(SideBarContainerType.Overlay) {
      this.toolList()
      Column() {
        // the top panel: the tools, then the shared panel's menus
        Row() {
          Button('☰', { type: ButtonType.Normal })
            .backgroundColor(Color.Transparent)
            .fontColor('#3B82F6')
            .onClick(() => {
              this.side = true;
            })
          Scroll() {
            BarView({ store: this.bar })
          }
          .scrollable(ScrollDirection.Horizontal)
          .scrollBar(BarState.Off)
          .layoutWeight(1)
        }
        .width('100%')
        .padding({ left: 4, right: 4 })
        if (this.app !== undefined) {
          // (a screen per tool: kept, and drawn anew when another tool is shown)
          ForEach([this.app.route], (route: string) => {
            ScreenView({ store: this.app !== undefined ? this.app.store(route) : ScreenStore.NONE })
          }, (route: string) => route)
        }
      }
      .width('100%')
      .height('100%')
      .backgroundColor($r('sys.color.background_primary'))
    }
    .showSideBar(this.side)
    .onChange((shown: boolean) => {
      this.side = shown;
    })
    .showControlButton(false)
    .sideBarWidth(300)
    .minSideBarWidth(240)
  }
}
