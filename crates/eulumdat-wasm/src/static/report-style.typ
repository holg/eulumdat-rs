// Report style, version 1.
//
// Every PDF report starts with this file and then calls `report` once. To
// give the reports another look, keep the names below and change what they
// stand for: the values at the top for colours, font, paper and foot line,
// the `report` function for the page itself. docs/theming.md lists what a
// style file must define.

// Links and marked values.
#let style-accent = rgb("#1d4ed8")
// Page headers, foot lines, captions.
#let style-muted = gray
// Small print under tables and pictures.
#let style-note = luma(100)
// Table lines, and the stronger ones round a table.
#let style-rule = luma(204)
#let style-rule-strong = luma(170)
// Boxes and table heads: their fill and their edge.
#let style-panel = luma(240)
#let style-panel-edge = luma(224)

// A foot line of your own for every report, e.g. [ACME Lighting · acme.example].
// `none` keeps each report's own line.
#let style-footer = none
// A font for every report, e.g. "Inter". `none` keeps each report's own.
#let style-font = none
// Another paper for every report, e.g. "us-letter". `none` keeps "a4".
#let style-paper = none
// Shown at the top right of the first page, e.g.
// image(bytes("<svg …>…</svg>"), height: 9mm). `none` shows nothing.
#let style-logo = none

// The page of a report. What a report passes:
//   title, author   for the PDF's properties
//   header          shown at the top of every page after the first, with the
//                   page number at the right
//   footer          the foot line (see style-footer); on the first page too
//                   unless footer-first is false
//   margin, flipped, size, font, lang, numbering, justify   as Typst names them
#let report(
  title: "",
  author: "",
  header: none,
  footer: none,
  footer-first: true,
  footer-align: right,
  margin: 2cm,
  flipped: false,
  size: 10pt,
  font: none,
  lang: "en",
  numbering: none,
  justify: false,
  body,
) = {
  set document(title: title, author: author)
  let foot = if style-footer != none { style-footer } else { footer }
  let face = if style-font != none { style-font } else { font }
  set page(
    paper: if style-paper != none { style-paper } else { "a4" },
    flipped: flipped,
    margin: margin,
    header: if header == none { none } else {
      context {
        if counter(page).get().first() > 1 {
          set text(size: 9pt, fill: style-muted)
          header
          h(1fr)
          counter(page).display()
        }
      }
    },
    footer: if foot == none { none } else {
      context {
        if footer-first or counter(page).get().first() > 1 {
          set text(size: 8pt, fill: style-muted)
          align(footer-align, foot)
        }
      }
    },
  )
  set text(size: size, lang: lang)
  set text(font: face) if face != none
  set heading(numbering: numbering)
  set par(justify: justify)
  show link: set text(fill: style-accent)
  if style-logo != none {
    place(top + right, style-logo)
  }
  body
}
