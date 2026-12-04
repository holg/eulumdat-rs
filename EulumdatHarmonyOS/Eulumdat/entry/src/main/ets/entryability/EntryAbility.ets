import { AbilityConstant, Configuration, ConfigurationConstant, UIAbility, Want } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { window } from '@kit.ArkUI';
import { THEME } from '../candelabra/ScreenStore';

export default class EntryAbility extends UIAbility {
  onCreate(want: Want, launchParam: AbilityConstant.LaunchParam): void {
    hilog.info(0x0000, 'Candelabra', '%{public}s', 'Ability onCreate');
    this.followAppearance(this.context.config.colorMode);
  }

  onConfigurationUpdate(config: Configuration): void {
    this.followAppearance(config.colorMode);
  }

  /** The views draw pictures with the theme's ink: they read whether it is dark. */
  private followAppearance(mode: ConfigurationConstant.ColorMode | undefined): void {
    THEME.dark = mode === ConfigurationConstant.ColorMode.COLOR_MODE_DARK;
  }

  onDestroy(): void {
    hilog.info(0x0000, 'Eulumdat', '%{public}s', 'Ability onDestroy');
  }

  onWindowStageCreate(windowStage: window.WindowStage): void {
    hilog.info(0x0000, 'Eulumdat', '%{public}s', 'Ability onWindowStageCreate');

    // (the page's main picture is as high as the window less the bars)
    try {
      AppStorage.setOrCreate('candelabra.windowHeight', windowStage.getMainWindowSync().getWindowProperties().windowRect.height);
    } catch (e) {
      AppStorage.setOrCreate('candelabra.windowHeight', 1600);
    }
    windowStage.loadContent('pages/Index', (err) => {
      if (err.code) {
        hilog.error(0x0000, 'Eulumdat', 'Failed to load content. Cause: %{public}s', JSON.stringify(err) ?? '');
        return;
      }
      hilog.info(0x0000, 'Eulumdat', 'Succeeded in loading content.');
    });
  }

  onWindowStageDestroy(): void {
    hilog.info(0x0000, 'Eulumdat', '%{public}s', 'Ability onWindowStageDestroy');
  }

  onForeground(): void {
    hilog.info(0x0000, 'Eulumdat', '%{public}s', 'Ability onForeground');
  }

  onBackground(): void {
    hilog.info(0x0000, 'Eulumdat', '%{public}s', 'Ability onBackground');
  }
}
