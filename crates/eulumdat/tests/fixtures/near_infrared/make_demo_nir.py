#!/usr/bin/env python3
"""Demo warm white LED with an 850 nm emitter (synthetic, our numbers).

Writes, next to this script:
  demo_led_2700k_nir.spd   relative spectrum, 380-950 nm at 1 nm: a warm
                           white LED (blue pump, broad phosphor, a red
                           component) plus a near-infrared emitter at 850 nm
                           (FWHM 40 nm). "Measured to 950 nm": the range the
                           near-infrared weighting preset needs.
  demo_led_nir_lamp.ldt    a plain rotationally symmetric lamp (800 lm,
                           cos^2 beam) as the body.

It is not a product and not the lamp of any study. The numbers are pinned
in crates/eulumdat-app/src/screens/weighting/tests.rs
(2705 K, near infrared 750-950 nm 3.59 mW/lm = 0.50 x incandescent).

The editor template is the ATLA document of both:
  eulumdat convert demo_led_nir_lamp.ldt demo_led_2700k_nir.xml --spd demo_led_2700k_nir.spd
"""
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))

# amplitude, centre (nm), sigma (nm)
COMPONENTS = [
    (0.330, 449.0, 13.0),  # blue pump
    (1.000, 592.0, 57.0),  # broad phosphor
    (0.400, 628.0, 20.0),  # red component
    (4.850, 850.0, 17.0),  # near-infrared emitter (FWHM 40 nm)
]


def spectrum():
    vals = []
    for wl in range(380, 951):
        v = sum(a * math.exp(-0.5 * ((wl - c) / s) ** 2) for a, c, s in COMPONENTS)
        vals.append((wl, v))
    peak = max(v for _, v in vals)
    return [(wl, v / peak) for wl, v in vals]


def write_spd(path):
    with open(path, "w", newline="\n") as f:
        f.write("# Demo LED 2700 K with an 850 nm emitter - synthetic spectrum (Candelabra demo, not a product)\n")
        f.write("# Wavelength[nm]\tRelative_Power\n")
        for wl, v in spectrum():
            f.write(f"{wl}\t{v:.6f}\n")


def write_ldt(path):
    k = 2.0
    i0 = 1000.0 * (k + 1.0) / (2.0 * math.pi)  # cd/klm for 1000 lm
    gammas = [5 * i for i in range(37)]  # 0..180
    values = [i0 * math.cos(math.radians(g)) ** k if g < 90 else 0.0 for g in gammas]
    lines = [
        "Candelabra demo (synthetic, not a product)",
        "1",  # Ityp: point source, rotationally symmetric
        "1",  # Isym
        "1",  # Mc
        "0",  # Dc
        str(len(gammas)),
        "5",  # Dg
        "synthetic",
        "Demo LED lamp 2700 K with an 850 nm emitter (synthetic spectrum)",
        "DEMO-LED-2700-NIR",
        "demo_led_nir_lamp.ldt",
        "2026-12-06 Candelabra",
        "120", "0", "80",  # diameter, width, height (mm)
        "100", "0",  # luminous area diameter, width
        "0", "0", "0", "0",  # luminous area heights C0/C90/C180/C270
        "100",  # downward flux fraction
        "100",  # LOR
        "1",  # conversion factor
        "0",  # tilt
        "1",  # lamp sets
        "1", "LED", "800", "2700K", "1B", "12",
    ]
    lines += ["0"] * 10  # direct ratios (recomputed by the tools)
    lines += ["0"]  # C angle
    lines += [f"{g}" for g in gammas]
    lines += [f"{v:.1f}" for v in values]
    with open(path, "w", newline="") as f:
        f.write("\r\n".join(lines) + "\r\n")


if __name__ == "__main__":
    write_spd(os.path.join(HERE, "demo_led_2700k_nir.spd"))
    write_ldt(os.path.join(HERE, "demo_led_nir_lamp.ldt"))
    print("wrote demo_led_2700k_nir.spd and demo_led_nir_lamp.ldt")
