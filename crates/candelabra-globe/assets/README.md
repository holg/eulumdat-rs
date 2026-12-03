# The globe's layers

Copied from geodb-rs (`crates/geodb-globe/assets/mini/`, revision
ce02968), which builds them; it does not export the files themselves.

- `elev.bin`: the relief (hill shading, isohypses). ETOPO 2022 (NOAA
  National Centers for Environmental Information, public domain), reduced
  to 1024 x 512, one byte a cell, gzipped (`geodb_globe::relief`).
- `coast.bin`: the coastlines and lakes as lines. Natural Earth 1:50m
  physical vectors (public domain), packed by `geodb_globe::mini::pack_coast`.
