# Lumen brand

The Lumen identity is a symbol called **Lintel** plus a wordmark built from Geist. Both are monochrome.
The files are in `ui/public/brand/`. The Windows, macOS and store icons in `src-tauri/icons/` are rendered from the same paths.

## The symbol: Lintel

**Idea.** An L made of two solid slabs that meet on a mitre. The joint is opened by a narrow channel, so light passes through the corner.
"Lumen" is a unit of light. In architecture and anatomy, a lumen is also an opening that lets something through.
The mark is a structure with exactly one opening.

**Construction** (on a 100-unit grid, `logo-symbol.svg`):

| Element | Value | Why |
|---|---|---|
| Stem width : base height | 27 : 23.5 (= 130 : 113) | The ratio of the L in the wordmark (Geist SemiBold), so symbol and name share one joint |
| Bounding box | x 18.5–86.5, y 11–87 | Shifted 1.5 units right of centre to balance the weight of the stem |
| Channel | 6.5 wide, on the line from the L's outer corner to its inner corner | The channel angle comes from the letter's proportions, not a stock 45° |
| Chamfer | Cuts the outer corner perpendicular to the channel, 9 units in | Neither slab ends in a needle |
| Corner radii | 3 on outer corners, 1.2 on cut edges | Crisp but not sharp |

**Small sizes.** At 24 px and below the channel closes. Use `logo-symbol-16.svg`, a separate cut with a heavier stem (33) and a wider channel (12).
`favicon.svg` and the 16, 20 and 24 px app icons use this cut.

## The wordmark

The typeface is Geist, which the whole app uses, converted to outlines at weight 600 and spaced by hand:

- tracking −18 / 1000 em;
- L to u: a further −38, because the L's open upper right otherwise reads as "L umen";
- u–m −6, m–e −4, e–n −4.

The wordmark never appears as live text, so it always looks the same.

## Lockups

| File | Use |
|---|---|
| `logo-primary.svg` | **Primary logo.** The wordmark with the Lintel channel in its L. Use it where the name stands alone, at a cap height of 20 px or more. Below that the channel reads as a notch. |
| `logo-wordmark.svg` | Plain wordmark, same spacing. Use it at small sizes (the app sidebar) and next to the symbol. |
| `logo-horizontal.svg` | Symbol plus plain wordmark. The symbol box is 1.3 × the cap height, with a gap of 0.42 × the box. Use it only when the symbol must appear with the name. Never pair the symbol with the primary logo, which would show two channelled Ls. |
| `logo-symbol.svg` | The symbol alone: app UI, avatars, places with no room for the name. |
| `logo-symbol-16.svg` | The symbol at 24 px and below. |
| `app-icon.svg` | The app icon: the symbol in white at 62% on a black rounded tile (radius 23 / 100). |
| `favicon.svg` | The app icon built from the small-size cut. |
| `logo-black.svg`, `logo-white.svg` | The primary logo in pure black and pure white, for one-colour reproduction. |

In the app the logo appears in these places:

- sidebar: plain wordmark, 12 px high;
- empty chat screen: symbol;
- reply loader: symbol, pulsing;
- Settings → About: app icon and primary logo;
- window, taskbar, tray and installer: the app icon.

## Colour

- **Ink:** #0a0a0a. **Paper:** #fafafa. On screen, the logo takes the theme's text colour (`currentColor`), #171717 in light and #ededed in dark.
- Neutral grey, from the app palette, is used only for supporting text.
- No other colours, gradients, shadows or outlines on the mark.

## Clear space and minimum size

- **Clear space:** keep at least the channel-to-edge distance of the symbol (the stem width, 27 units) clear on every side. For the wordmark, keep at least the height of the x-height clear.
- **Minimum sizes:**
  - symbol: 16 px, using the small cut below 25 px;
  - primary logo: 20 px cap height;
  - plain wordmark: 9 px cap height.

## Don't

- Don't redraw, stretch, rotate or outline the symbol, or change its channel angle.
- Don't set "Lumen" in live text and call it the logo. Use the outlined files.
- Don't place the symbol next to the primary logo.
- Don't add colour, gradients, glows or effects.
- Don't use any other company's logo, Anthropic's included, as part of Lumen's branding.

## Status

- The symbol was checked by eye against public collections of letter-L logos and showed no close match. That check was not a trademark search.
- Run a formal trademark search before a public release.
- The repository has no licence file, so the About page states no licence for Lumen itself. It lists only the third-party licences.
