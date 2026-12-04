# Candelabra on HarmonyOS

The HarmonyOS app shows Candelabra's tools: the shared screens of the Rust
app core (`crates/eulumdat-app`), drawn by an ArkUI renderer that interprets
the screens' protocol at run time (docs/ui-protocol.md). As on the web,
SwiftUI, egui and Android, no tool is written for this platform: a tool
written once in Rust appears here.

```
Rust app core (crates/eulumdat-app)
  └─ eulumdat-app-ffi: libcandelabra.so, its C surface `cnd_*` (src/c_abi.rs)
       └─ entry/src/main/cpp/candelabra_napi.cpp: NAPI module libcandelabra_napi.so
            └─ entry/src/main/ets/candelabra: the ArkUI renderer and shell
                 Protocol.ets     the protocol as ArkTS values
                 ScreenStore.ets  one observed box per node, events, pictures
                 NodeView.ets     every node kind, the layout kinds
                 Controls.ets     fields, sliders, choices, buttons, files
                 Output.ets       texts, values, notices, tables, cards
                 GraphicView.ets  plans and diagrams: handles, drawing, pinch
                 Shell.ets        effects (files, reports, clipboard, kept values),
                                  the app state (screens kept per tool, Back)
```

## Build

```bash
./scripts/build-harmonyos.sh          # library + debug HAP (unsigned)
./scripts/build-harmonyos.sh libs     # only libcandelabra.so into entry/libs
```

Needs the OpenHarmony native SDK (`OHOS_NATIVE`, default
`~/Library/OpenHarmony/Sdk/20/native`), DevEco Studio's command-line tools
(`DEVECO`, default `/Applications/DevEco-Studio.app/Contents`) and the Rust
target `aarch64-unknown-linux-ohos`. Signing and running on a device go
through DevEco Studio. The text recognition's models are copied into
`entry/src/main/resources/rawfile/ocr` when present.

The Light scene, the globe and the Bevy tools are not on HarmonyOS yet
(docs/parity.md).

## The standalone Cangjie test

`src/` (Cangjie) and `cjpm.toml` are an earlier command-line test against the
older `eulumdat-harmonyos-ffi` library; the app no longer uses them.
