#!/usr/bin/env python3
"""Synthetic demo files for the GLDF editor and the L3D editor (Candelabra
demo data, our own numbers, not a product).

Writes next to this script:
  demo_pendant.l3d    a round pendant luminaire: housing, diffuser, rod,
                      canopy (one OBJ with an MTL), one light-emitting object
  demo_pendant.gldf   a GLDF with that model, the demo LED downlight
                      photometry (crates/eulumdat/tests/fixtures/colour_quality)
                      and four more made from it; five variants: four
                      housing colours, three light colours, two beams

Deterministic: the same bytes on every run (fixed dates, fixed order).
"""
import math
import os
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
CQ = os.path.join(HERE, "..", "..", "eulumdat", "tests", "fixtures", "colour_quality")
STAMP = (2026, 12, 16, 12, 0, 0)
SEGMENTS = 48


class Obj:
    def __init__(self):
        self.v = []
        self.lines = ["# Candelabra demo pendant (synthetic), units mm, z up", "mtllib pendant.mtl"]

    def vert(self, x, y, z):
        self.v.append((x, y, z))
        return len(self.v)

    def ring(self, r, z):
        return [
            self.vert(r * math.cos(2 * math.pi * i / SEGMENTS), r * math.sin(2 * math.pi * i / SEGMENTS), z)
            for i in range(SEGMENTS)
        ]

    def part(self, name, material):
        self.lines += [f"g {name}", f"usemtl {material}"]

    def face(self, *idx):
        self.lines.append("f " + " ".join(str(i) for i in idx))

    def wall(self, lower, upper):
        for i in range(SEGMENTS):
            j = (i + 1) % SEGMENTS
            self.face(lower[i], lower[j], upper[j], upper[i])

    def disc(self, ring, z, up):
        c = self.vert(0, 0, z)
        for i in range(SEGMENTS):
            j = (i + 1) % SEGMENTS
            if up:
                self.face(c, ring[i], ring[j])
            else:
                self.face(c, ring[j], ring[i])

    def cylinder(self, r, z0, z1, bottom=True, top=True):
        lo, hi = self.ring(r, z0), self.ring(r, z1)
        self.wall(lo, hi)
        if bottom:
            self.disc(lo, z0, False)
        if top:
            self.disc(hi, z1, True)

    def text(self):
        out = self.lines[:2] + [f"v {x:.3f} {y:.3f} {z:.3f}" for x, y, z in self.v] + self.lines[2:]
        return "\n".join(out) + "\n"


def pendant_obj():
    o = Obj()
    # housing: a flat drum, 300 mm across, its rim 4 mm below the diffuser
    o.part("housing", "housing")
    o.cylinder(150, 0, 70, bottom=False)
    outer, inner = o.ring(150, 0), o.ring(140, 0)
    for i in range(SEGMENTS):
        j = (i + 1) % SEGMENTS
        o.face(outer[i], inner[i], inner[j], outer[j])
    # diffuser: 280 mm across, set back 3 mm, in the light colour; the
    # light-emitting object lies 1 mm behind it, so pictures show the diffuser
    o.part("diffuser", "diffuser")
    o.disc(o.ring(140, 3), 3, False)
    # rod and canopy
    o.part("rod", "metal")
    o.cylinder(6, 70, 600, bottom=False, top=False)
    o.part("canopy", "housing")
    o.cylinder(50, 600, 630)
    return o.text()


# Housing finishes: key, RAL Classic number, name (en, de), colour (linear-ish Kd).
HOUSINGS = [
    ("anthracite", 7016, "Anthracite grey", "Anthrazitgrau", (0.160, 0.170, 0.190)),
    ("white", 9016, "Traffic white", "Verkehrsweiß", (0.930, 0.940, 0.920)),
    ("gold", 1036, "Pearl gold", "Perlgold", (0.460, 0.360, 0.180)),
    ("red", 3000, "Flame red", "Feuerrot", (0.640, 0.110, 0.100)),
]


# The diffuser in the light's colour (sRGB of a black body at that temperature,
# rounded), so a variant's picture shows its light colour.
LIGHT_COLOURS = {2700: (1.000, 0.663, 0.341), 3000: (1.000, 0.706, 0.420), 4000: (1.000, 0.820, 0.639)}


def mtl(kd, cct=3000):
    lc = LIGHT_COLOURS[cct]
    return f"""# Candelabra demo pendant (synthetic)
newmtl housing
Kd {kd[0]:.3f} {kd[1]:.3f} {kd[2]:.3f}
Ks 0.200 0.200 0.200
Ns 40
newmtl diffuser
Kd {lc[0]:.3f} {lc[1]:.3f} {lc[2]:.3f}
Ke {lc[0]:.3f} {lc[1]:.3f} {lc[2]:.3f}
newmtl metal
Kd 0.620 0.630 0.650
Ks 0.600 0.600 0.600
Ns 120
"""


STRUCTURE = """<?xml version="1.0" encoding="UTF-8"?>
<Luminaire xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="https://gldf.io/xsd/l3d/0.11.0/l3d.xsd">
  <Header>
    <Name>Demo pendant (synthetic, not a product)</Name>
    <Description>Candelabra demo data: a round pendant with one light-emitting object.</Description>
    <CreatedWithApplication>eulumdat-rs make_demo_gldf.py</CreatedWithApplication>
    <CreationTimeCode>2026-12-16T12:00:00Z</CreationTimeCode>
    <FormatVersion major="0" minor="11"/>
  </Header>
  <GeometryDefinitions>
    <GeometryFileDefinition id="geom_1" filename="pendant.obj" units="mm"/>
  </GeometryDefinitions>
  <Structure>
    <Geometry partName="pendant">
      <Position x="0" y="0" z="0"/>
      <Rotation x="0" y="0" z="0"/>
      <GeometryReference geometryId="geom_1"/>
      <LightEmittingObjects>
        <LightEmittingObject partName="LEO0">
          <Position x="0" y="0" z="0.004"/>
          <Rotation x="0" y="0" z="0"/>
          <Circle diameter="0.28"/>
        </LightEmittingObject>
      </LightEmittingObjects>
    </Geometry>
  </Structure>
</Luminaire>
"""

# Light: key, distribution, CCT, Ra, CRI group, lumens, watts.
LIGHTS = [
    ("wide-3000", "wide", 3000, 82, "1B", 2000, 18),
    ("wide-4000", "wide", 4000, 82, "1B", 2400, 20),
    ("narrow-2700", "narrow", 2700, 92, "1A", 1600, 16),
    ("narrow-4000", "narrow", 4000, 82, "1B", 1900, 17),
    ("wide-2700", "wide", 2700, 92, "1A", 1800, 18),
]
# Variants: housing key, light key (the first is the one the app opens).
VARIANTS = [
    ("anthracite", "wide-3000"),
    ("white", "wide-4000"),
    ("gold", "narrow-2700"),
    ("anthracite", "narrow-4000"),
    ("red", "wide-2700"),
]
BEAM = {"wide": ("wide beam", "breit strahlend"), "narrow": ("narrow beam", "eng strahlend")}
NARROW_POWER = 12


def ldt_name(light):
    return "demo_led_downlight.ldt" if light[0] == "wide-3000" else f"demo_pendant_{light[0].replace('-', '_')}.ldt"


def ldt_text(base, light):
    """The demo downlight's file with this light's header values; the narrow
    beam is cos^12 below the horizon, scaled to 1000 lm (LOR 100 %)."""
    key, dist, cct, ra, group, lm, watts = light
    if key == "wide-3000":
        return base
    lines = base.decode("latin-1").split("\r\n") if b"\r\n" in base else base.decode("latin-1").split("\n")
    lines[8] = f"Demo LED pendant {cct} K, Ra {ra}, {BEAM[dist][0]} (synthetic)"
    lines[9] = f"DEMO-LED-{cct}-{dist.upper()}"
    lines[10] = ldt_name(light)
    lines[28] = str(lm)
    lines[29] = f"{cct}K"
    lines[30] = group
    lines[31] = str(watts)
    if dist == "narrow":
        peak = 1000.0 * (NARROW_POWER + 1) / (2 * math.pi)
        for i in range(37):
            g = math.radians(5 * i)
            v = peak * math.cos(g) ** NARROW_POWER if i < 18 else 0.0
            lines[80 + i] = f"{v:.1f}"
    return "\n".join(lines).encode("latin-1")


def models():
    """The models the variants need: (housing key, CCT), in the variants' order."""
    lights = {l[0]: l for l in LIGHTS}
    out = []
    for hk, lk in VARIANTS:
        m = (hk, lights[lk][2])
        if m not in out:
            out.append(m)
    return out


def product_xml():
    housings = {h[0]: h for h in HOUSINGS}
    lights = {l[0]: l for l in LIGHTS}
    files, photometries, sources, emitters, geometries, variants = [], [], [], [], [], []
    for l in LIGHTS:
        key, dist, cct, ra, group, lm, watts = l
        files.append(f'      <File id="ldt-{key}" contentType="ldc/eulumdat" type="localFileName">{ldt_name(l)}</File>')
        photometries.append(f'      <Photometry id="ph-{key}"><PhotometryFileReference fileId="ldt-{key}"/></Photometry>')
        emitters.append(f"""      <Emitter id="em-{key}">
        <FixedLightEmitter>
          <PhotometryReference photometryId="ph-{key}"/>
          <LightSourceReference fixedLightSourceId="ls-{cct}"/>
          <RatedLuminousFlux>{lm}</RatedLuminousFlux>
        </FixedLightEmitter>
      </Emitter>""")
    for cct, ra, watts in sorted({(l[2], l[3], l[6]) for l in LIGHTS if l[0] in ("narrow-2700", "wide-3000", "wide-4000")}):
        sources.append(f"""      <FixedLightSource id="ls-{cct}">
        <Name><Locale language="en">LED {cct} K, Ra {ra}</Locale><Locale language="de">LED {cct} K, Ra {ra}</Locale></Name>
        <RatedInputPower>{watts}</RatedInputPower>
        <ColorInformation>
          <ColorRenderingIndex>{ra}</ColorRenderingIndex>
          <CorrelatedColorTemperature>{cct}</CorrelatedColorTemperature>
        </ColorInformation>
      </FixedLightSource>""")
    for hk, cct in models():
        files.append(f'      <File id="geo-{hk}-{cct}" contentType="geo/l3d" type="localFileName">demo_pendant_{hk}_{cct}.l3d</File>')
        geometries.append(f"""      <ModelGeometry id="geom-{hk}-{cct}">
        <GeometryFileReference fileId="geo-{hk}-{cct}" levelOfDetail="High"/>
      </ModelGeometry>""")
    for n, (hk, lk) in enumerate(VARIANTS, 1):
        _, ral, en, de, _ = housings[hk]
        _, dist, cct, ra, _, lm, _ = lights[lk]
        variants.append(f"""      <Variant id="v-{n}">
        <ProductNumber><Locale language="en">DEMO-PENDANT-{n:02d}</Locale></ProductNumber>
        <Name><Locale language="en">{en}, {cct} K, {lm} lm, {BEAM[dist][0]}</Locale><Locale language="de">{de}, {cct} K, {lm} lm, {BEAM[dist][1]}</Locale></Name>
        <Mountings><Ceiling><Pendant pendantLength="600"/></Ceiling></Mountings>
        <Geometry>
          <ModelGeometryReference geometryId="geom-{hk}-{cct}">
            <EmitterReference emitterId="em-{lk}">
              <EmitterObjectExternalName>LEO0</EmitterObjectExternalName>
            </EmitterReference>
          </ModelGeometryReference>
        </Geometry>
        <DescriptiveAttributes>
          <Marketing>
            <HousingColors>
              <HousingColor ral="{ral}" language="en">{en}</HousingColor>
              <HousingColor ral="{ral}" language="de">{de}</HousingColor>
            </HousingColors>
          </Marketing>
        </DescriptiveAttributes>
      </Variant>""")
    nl = "\n"
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<Root xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="https://gldf.io/xsd/gldf/1.0.0-rc.3/gldf.xsd">
  <Header>
    <Manufacturer>Candelabra demo (synthetic, not a product)</Manufacturer>
    <FormatVersion major="1" minor="0" pre-release="3"/>
    <CreatedWithApplication>eulumdat-rs make_demo_gldf.py</CreatedWithApplication>
    <GldfCreationTimeCode>2026-12-16T12:00:00Z</GldfCreationTimeCode>
    <UniqueGldfId>0b0f6c1e-5e2b-4c43-9a6e-6f1d2d6a0011</UniqueGldfId>
    <Author>Candelabra</Author>
  </Header>
  <GeneralDefinitions>
    <Files>
{nl.join(files)}
    </Files>
    <Photometries>
{nl.join(photometries)}
    </Photometries>
    <LightSources>
{nl.join(sources)}
    </LightSources>
    <Emitters>
{nl.join(emitters)}
    </Emitters>
    <Geometries>
{nl.join(geometries)}
    </Geometries>
  </GeneralDefinitions>
  <ProductDefinitions>
    <ProductMetaData>
      <UniqueProductId>0b0f6c1e-5e2b-4c43-9a6e-6f1d2d6a0012</UniqueProductId>
      <ProductNumber><Locale language="en">DEMO-PENDANT</Locale></ProductNumber>
      <Name><Locale language="en">Demo pendant luminaire</Locale><Locale language="de">Demo-Pendelleuchte</Locale></Name>
      <Description><Locale language="en">Synthetic demo data: a round LED pendant, 300 mm, in four housing colours, three light colours and two beams, with its 3D models and light distributions.</Locale><Locale language="de">Synthetische Demodaten: eine runde LED-Pendelleuchte, 300 mm, in vier Gehäusefarben, drei Lichtfarben und zwei Ausstrahlungen, mit 3D-Modellen und Lichtverteilungen.</Locale></Description>
    </ProductMetaData>
    <Variants>
{nl.join(variants)}
    </Variants>
  </ProductDefinitions>
</Root>
"""


def write_zip(path, entries):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in entries:
            info = zipfile.ZipInfo(name, date_time=STAMP)
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, data)
    print("wrote", path, os.path.getsize(path), "bytes")


def l3d_entries(kd, cct=3000):
    return [
        ("structure.xml", STRUCTURE.encode()),
        ("geom_1/pendant.obj", pendant_obj().encode()),
        ("geom_1/pendant.mtl", mtl(kd, cct).encode()),
    ]


def zip_bytes(entries):
    import io

    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in entries:
            info = zipfile.ZipInfo(name, date_time=STAMP)
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, data)
    return buf.getvalue()


def main():
    # the model by itself: the first housing colour
    write_zip(os.path.join(HERE, "demo_pendant.l3d"), l3d_entries(HOUSINGS[0][4]))
    base = open(os.path.join(CQ, "demo_led_downlight.ldt"), "rb").read()
    entries = [("product.xml", product_xml().encode())]
    entries += [(f"ldc/{ldt_name(l)}", ldt_text(base, l)) for l in LIGHTS]
    housings = {h[0]: h for h in HOUSINGS}
    entries += [
        (f"geo/demo_pendant_{hk}_{cct}.l3d", zip_bytes(l3d_entries(housings[hk][4], cct)))
        for hk, cct in models()
    ]
    write_zip(os.path.join(HERE, "demo_pendant.gldf"), entries)


if __name__ == "__main__":
    main()
