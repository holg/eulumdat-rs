# eulumdat-app

The Candelabra application core: the part of the app that the web app
(Leptos, WebAssembly) and the native apps (SwiftUI on iPhone, iPad and Mac
through `eulumdat-app-ffi`) share beyond the domain crates (`eulumdat`,
`eulumdat-spectrum`, …): app state as plain data, the app's file formats
(projects, `*.candelabra.json`) and its use cases. No browser or OS code.
