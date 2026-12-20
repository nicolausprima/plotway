# Tilework — Style Reference
> Dark, calm and lit in pixels: a forest-night page, black-moss panels, and one Signal Lime light drawn in tiles.

**Theme:** dark · **Source:** Recto included "tilework", version 5

Values in this file are for reading. `theme.css` is the source of truth.

## Summary

Tilework is a quiet dark system for a product that talks plainly. The page
is a deep forest green, never black; panels and cards sit on black moss, one
step darker. Signal Lime is the only light: it fills the one primary action
and the brightest pixels, and covers under three percent of any page. Type
is one face for words, Inter at 400 and 480, with nothing bold; headlines
are plain sentences that end in a full stop. The character comes from the
imagery: square tiles and dot shaders lit from the upper right, and
dot-matrix numerals for the facts worth counting. It refuses gradients as
decoration, drop shadows, photography of people and a second bright hue.

## Colors

| Name | Token | Value | Role |
|---|---|---|---|
| Forest Night | `--color-forest-night` | `#253a31` | The ground of every page and section |
| Black Moss | `--color-black-moss` | `#0d1611` | Panels, cards, bands and the dark side of every tile |
| Signal Lime | `--color-signal-lime` | `#d1f472` | The one primary action, links and the lit pixels — nothing else |
| Oat | `--color-oat` | `#f1eee7` | Tags, and the brightest tile in a picture |
| Chalk | `--color-chalk` | `#f4f6ef` | Text |
| Sage | `--color-sage` | `#bdcbc2` | Leads and quiet text |
| Lichen | `--color-lichen` | `#9aa09a` | Hints and captions |
| Spruce | `--color-spruce` | `#44564d` | Rules, outlines and field edges |
| Fern | `--color-fern` | `#4b6534` | A deep green for pictures only; never text, never a surface |
| Ember Coral | `--color-ember-coral` | `#ff7a5c` | Errors only |

Nine colours make a page; Fern, when used at all, lives only inside the pictures. Lime stays
under three percent of a screen: if a layout needs more lime to work, it has
too many actions.

## Roles

| Role | Token | Points at | Value |
|---|---|---|---|
| Page background | `--color-surface` | `--color-forest-night` | `#253a31` |
| Raised surface | `--color-surface-raised` | `--color-black-moss` | `#0d1611` |
| Text | `--color-ink` | `--color-chalk` | `#f4f6ef` |
| Muted text | `--color-ink-muted` | `--color-sage` | `#bdcbc2` |
| Border | `--color-border` | `--color-spruce` | `#44564d` |
| Primary action | `--color-brand` | `--color-signal-lime` | `#d1f472` |
| Text on primary | `--color-on-brand` | `--color-black-moss` | `#0d1611` |
| Accent | `--color-accent` | `--color-oat` | `#f1eee7` |
| Text on accent | `--color-on-accent` | `--color-black-moss` | `#0d1611` |
| Link | `--color-link` | `--color-signal-lime` | `#d1f472` |
| Danger | `--color-danger` | `--color-ember-coral` | `#ff7a5c` |
| Faint text | `--color-ink-faint` | `--color-lichen` | `#9aa09a` |
| Strong surface | `--color-surface-strong` | `--color-spruce` | `#44564d` |
| Highlight | `--color-highlight` | `--color-sage` | `#bdcbc2` |
| Display face | `--font-display` | `--font-tilework-sans` | `"Inter", ui-sans-serif, system-ui, -apple-system, "Helvetica Neue", Arial, sans-serif` |
| Body face | `--font-body` | `--font-tilework-sans` | same as display |

The accent is oat, not a colour: tags are light pills on the dark page, so
lime is never spent on labels. A floating layer is `--color-surface-overlay`,
black moss at 92% over what is behind it, blurred by `--blur-overlay`
(`16px`).

## Typography

**Inter** is the only face for words: headlines, prose, labels, buttons.
Shipped in `source/fonts/` (SIL OFL) as one variable file. Two weights
only, and nothing bold:

| Weight | Token | Value |
|---|---|---|
| Prose, labels, buttons | `--font-weight-regular` | `400` |
| Headlines and numbers | `--font-weight-display` | `480` |

Headlines are plain sentences that end in a full stop ("Bring the hard
question."), tracked tight: -0.02em at `--text-heading`, -0.03em at
`--text-display`.

**Doto** is not a second voice. It is a dot-matrix face, shipped in
`source/fonts/` (SIL OFL), that draws numerals and short signs the way the
pixel imagery draws pictures: a statistic, a date, a seat count, a step
number (`540`, `THU 4PM`, `2 OF 4 SEATS`). Never a sentence, never a
heading. Set it through `--font-matrix` (`"Doto", var(--font-mono)`), in
capitals and digits, at weight 700 or more, in `--color-brand` or
`--color-ink`.

### Type scale

| Step | Size token | Size | Leading token | Leading |
|---|---|---|---|---|
| caption (small print) | `--text-caption` | `14px` | `--leading-caption` | `1.4` |
| body-sm (cards, forms) | `--text-body-sm` | `16px` | `--leading-body-sm` | `1.5` |
| body (prose) | `--text-body` | `18px` | `--leading-body` | `1.5` |
| label (buttons, nav) | `--text-label` | `20px` | `--leading-label` | `1.2` |
| subheading | `--text-subheading` | `24px` | `--leading-subheading` | `1.4` |
| lead (under a headline) | `--text-lead` | `32px` | `--leading-lead` | `1.45` |
| title (card and section titles) | `--text-title` | `44px` | `--leading-title` | `1.25` |
| heading (section headlines) | `--text-heading` | `64px` | `--leading-heading` | `1.04` |
| display (one per page) | `--text-display` | `100px` | `--leading-display` | `1` |

Large button labels sit at `--text-label-lg` (`28px`); tags sit at
`--text-body-sm`.

## Spacing & shapes

Base unit 8px; density calm.

| Step | Token | Value |
|---|---|---|
| xs | `--space-xs` | `8px` |
| sm | `--space-sm` | `16px` |
| md | `--space-md` | `24px` |
| lg | `--space-lg` | `32px` |
| xl | `--space-xl` | `48px` |
| 2xl (page margin) | `--space-2xl` | `72px` |

### Radius

| Element | Token | Value |
|---|---|---|
| Fields, small tiles | `--radius-sm` | `8px` |
| Cards, panels | `--radius-md` | `16px` |
| Large panels, pictures | `--radius-lg` | `24px` |
| Buttons, tags | `--radius-pill` | `999px` |

### Shadows

| Use | Token | Value |
|---|---|---|
| Cards | `--shadow-card` | `none` |
| Floating layers | `--shadow-overlay` | `none` |

Depth comes from the step between Forest Night and Black Moss, never from a
shadow.

### Layout

| Measure | Token | Value |
|---|---|---|
| Content width | `--page-max-width` | `1200px` |
| Side margin | `--page-margin` | `72px` |
| Between sections | `--section-gap` | `120px` |

Grids wrap from four columns to one between 1440 and 390; type steps down a
size on a phone; the pixel light slides out of the text's way.

## Components

Component files live in `components/`: `button.html`, `card.html`,
`badge.html`, `text-field.html`, and the `page-layouts.html` and
`slide-layouts.html` sets. The nav, section heading, quote, footer and the
imagery are patterns the examples draw by hand.

### Button — `button.html`
A pill at `--radius-pill`, Inter 400 at `--text-label` (md) or
`--text-label-lg` (lg), never bold. Primary: `--color-brand` fill,
`--color-on-brand` label; one per view. Secondary: `--color-accent` (oat)
fill, `--color-on-accent` label. Ghost: transparent, a 1px
`--color-ink-muted` edge drawn inside, `--color-ink` label. The icon is one
square pixel in the label's colour. Focus draws a 2px `--color-brand` ring
2px out, as a field's does.

### Tag — `badge.html`
An oat pill: `--color-accent` fill, `--color-on-accent` label in Inter 400
at `--text-body-sm`, `--radius-pill`. It names a time, a topic or a status
("Office hours · every Thursday, 4pm"), never an action. The neutral tone
is black moss with a `--color-border` edge, for a topic in a list of many.

### Card — `card.html`
`--color-surface-raised` on the page, `--radius-md`, no border, no shadow,
`--space-lg` padding. A dot-shader glow lit from its top right, a title in
Inter 480 at `--text-subheading`, body at `--text-body-sm` in
`--color-ink-muted` with an oat tag under it, and one ghost button at the
foot.

### Field — `text-field.html`
A label in `--color-ink` at `--text-body-sm`, then a 48px box:
`--color-surface` fill inside a panel, 1px `--color-border` edge,
`--radius-sm`; a hint in `--color-ink-faint` under it. The placeholder is an
example in the brand's voice ("Tip payroll for restaurants."). Focus turns
the edge `--color-brand` and draws a 2px ring 2px out; an error turns them
`--color-danger` and says why under the box.

### Link
`--color-link` with a 1px underline 4px below the text.

### Section heading
A tag, then a sentence at `--text-heading` in Inter 480, then a lead in
`--color-ink-muted` at `--text-body` or `--text-subheading`.

### Numbers band
A black-moss band holding three or four facts: the number in Doto at
56px, one step under `--text-heading`, its meaning under it in `--color-ink-muted`, and the
footnote that keeps the number honest.

## Imagery

Pictures are made of light, not photographs, and always lit from the upper
right.

- **Tiles.** Squares on a strict grid, 1px apart, in an eight-tone ladder
  of lime mixed into Black Moss (12% up to 82%), then full lime, then Oat
  for the brightest tile. Ribbons rise toward the upper right; monograms
  are initials set in tiles.
- **Dot shaders.** Small round dots on a grid, brighter where the light
  lands: a glow, a beam, a ripple, an arch. They sit behind a section or at
  the top of a card, never under text.
- **Dot-matrix numerals.** Numbers set in Doto read as part of the same
  picture.
- **Portraits and marks.** A person is drawn in tiles, never photographed:
  textured tiles (two or three stripes, a check, four holes) on the
  ladder's tones, full lime and Oat for the brightest few. Each texture is
  one `<pattern>` the page defines once; a part copied without it falls
  back to its tone. A company's mark is a small tile drawing of its own.

On a phone the light moves to the top or the edge and leaves the text
alone. Tile tones are mixes of the roles (`--color-brand` into
`--color-surface-raised`), so the pictures follow the theme.

## Do's and Don'ts

### Do
- Keep `--color-surface` as the page and `--color-surface-raised` for every panel and card.
- Spend `--color-brand` on one primary action per view, links and the lit pixels.
- Write headlines as plain sentences with a full stop, in Inter 480.
- Put numbers worth counting in Doto, in a band of their own.
- Light every picture from the upper right.
- Use oat tags to name times and topics.

### Don't
- Don't set anything bold, and don't add a second face for words.
- Don't use lime for tags, headings, borders or large fills.
- Don't add drop shadows or decorative gradients.
- Don't put a picture under text.
- Don't use pure black or pure white.
- Don't use Ember Coral except for an error.

## Surfaces

| Level | Name | Token | Value | Purpose |
|---|---|---|---|---|
| 0 | Forest Night | `--color-forest-night` | `#253a31` | The page |
| 1 | Black Moss | `--color-black-moss` | `#0d1611` | Panels, cards, bands, the form |
| 2 | Spruce | `--color-spruce` | `#44564d` | Rules, outlines, a selected row |

## Agent prompt guide

| Use | Token | Value |
|---|---|---|
| Page | `--color-surface` | `#253a31` |
| Panels | `--color-surface-raised` | `#0d1611` |
| Text | `--color-ink` | `#f4f6ef` |
| The light | `--color-brand` | `#d1f472` |
| Tags | `--color-accent` | `#f1eee7` |
| Prose | `--text-body` | `18px` |

- "A hero in Tilework: an oat tag, a two-line sentence at `--text-display` in Inter 480 ending in a full stop, a lead in `--color-ink-muted`, one lime pill and one outlined pill; a tile ribbon rising to the upper right behind the empty side."
- "A numbers band: `--color-surface-raised`, four facts in Doto at 56px in `--color-brand`, each meaning under it in `--color-ink-muted` at `--text-body-sm`."
- "A card: black moss, `--radius-md`, a dot-shader glow in its top right, a title at `--text-subheading`, two lines of quiet text, an oat tag and one ghost button."
