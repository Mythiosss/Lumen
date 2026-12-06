---
name: Lumen
description: A bring-your-own-key, multi-provider desktop AI workspace, in monochrome Geist precision.
colors:
  bg: "#ffffff"
  side: "#fafafa"
  text: "#171717"
  muted: "#666666"
  faint: "#8f8f8f"
  line: "#ebebeb"
  line-strong: "#dedede"
  bubble: "#f2f2f2"
  card: "#ffffff"
  hover: "#f0f0f0"
  accent-strong: "#383838"
  blue: "#005ff2"
  danger: "#d8262c"
  danger-bg: "#ffebeb"
  danger-text: "#b4161b"
  code-bg: "#fafafa"
  bg-dark: "#0a0a0a"
  side-dark: "#000000"
  text-dark: "#ededed"
  muted-dark: "#a1a1a1"
  faint-dark: "#7d7d7d"
  line-dark: "#232323"
  line-strong-dark: "#333333"
  bubble-dark: "#1a1a1a"
  card-dark: "#111111"
  hover-dark: "#1a1a1a"
  accent-strong-dark: "#d4d4d4"
  blue-dark: "#52a8ff"
  danger-dark: "#ff6166"
  danger-bg-dark: "#2a1314"
  danger-text-dark: "#ffb3b3"
  code-bg-dark: "#0f0f0f"
typography:
  display:
    fontFamily: "Geist, Segoe UI, system-ui, sans-serif"
    fontSize: "clamp(26px, 3.2vw, 32px)"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.035em"
    fontFeature: "'ss01'"
  headline:
    fontFamily: "Geist, Segoe UI, system-ui, sans-serif"
    fontSize: "18px"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "-0.025em"
    fontFeature: "'ss01'"
  title:
    fontFamily: "Geist, Segoe UI, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "-0.03em"
    fontFeature: "'ss01'"
  body-reading:
    fontFamily: "Geist, Segoe UI, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.75
    fontFeature: "'ss01'"
  body:
    fontFamily: "Geist, Segoe UI, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "'ss01'"
  body-small:
    fontFamily: "Geist, Segoe UI, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "'ss01'"
  label:
    fontFamily: "Geist, Segoe UI, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1.5
    fontFeature: "'ss01'"
  code:
    fontFamily: "Geist Mono, Consolas, ui-monospace, monospace"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.55
  mono-label:
    fontFamily: "Geist Mono, Consolas, ui-monospace, monospace"
    fontSize: "12px"
    fontWeight: 400
rounded:
  xs: "5px"
  sm: "6px"
  md: "8px"
  field: "9px"
  lg: "10px"
  xl: "12px"
  2xl: "14px"
  pill: "999px"
  circle: "50%"
spacing:
  hair: "2px"
  tight: "6px"
  base: "8px"
  row: "10px"
  block: "16px"
  gutter: "28px"
  header: "44px"
components:
  button-primary:
    backgroundColor: "{colors.text}"
    textColor: "{colors.bg}"
    rounded: "{rounded.field}"
    padding: "0 16px"
    height: "36px"
  button-secondary:
    backgroundColor: "{colors.card}"
    textColor: "{colors.text}"
    rounded: "{rounded.field}"
    padding: "0 16px"
    height: "36px"
  button-secondary-hover:
    backgroundColor: "{colors.hover}"
  button-danger:
    backgroundColor: "{colors.danger}"
    textColor: "{colors.bg}"
    rounded: "{rounded.field}"
    padding: "0 16px"
    height: "36px"
  send-button:
    backgroundColor: "{colors.text}"
    textColor: "{colors.bg}"
    rounded: "{rounded.md}"
    size: "32px"
  send-button-hover:
    backgroundColor: "{colors.accent-strong}"
  send-button-disabled:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.faint}"
  icon-button:
    textColor: "{colors.muted}"
    rounded: "{rounded.md}"
    size: "32px"
  icon-button-hover:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.text}"
  nav-row:
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "0 9px"
    height: "36px"
  nav-row-active:
    backgroundColor: "{colors.hover}"
  chip:
    textColor: "{colors.muted}"
    typography: "{typography.body-small}"
    rounded: "{rounded.pill}"
    padding: "0 13px"
    height: "34px"
  chip-hover:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.text}"
  composer:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.2xl}"
    width: "712px"
  user-bubble:
    backgroundColor: "{colors.bubble}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.2xl}"
    padding: "9px 15px"
  input:
    backgroundColor: "{colors.card}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.field}"
    padding: "8px 11px"
  menu:
    backgroundColor: "{colors.card}"
    textColor: "{colors.text}"
    rounded: "{rounded.lg}"
    padding: "5px"
  code-block:
    backgroundColor: "{colors.code-bg}"
    typography: "{typography.code}"
    rounded: "{rounded.lg}"
    padding: "14px 16px"
  dialog:
    backgroundColor: "{colors.bg}"
    rounded: "{rounded.xl}"
    padding: "22px 24px 24px"
    width: "min(460px, 92vw)"
---

# Design System: Lumen

## Overview

**Creative North Star: "The Quiet Instrument"**

Lumen is a chat client that steps out of the way of the conversation. The structure is the familiar desktop-assistant canon (left sidebar with Recents, a centered reading column, a floating composer card, a centered chat title), and the identity lives entirely in finish: black, white and neutral grey, 1px hairlines, Geist Sans for every word and Geist Mono for anything machine-shaped. It is calibrated to the Vercel / Geist craft bar: dense, exact, and quiet enough to read in for hours.

Light and dark are equal citizens, both driven by `prefers-color-scheme` from one set of custom properties; every rule here holds in both. Color carries almost no decoration: ink is the only "brand color", blue is reserved for signal (links, focus, selection), and red only appears where something is destroyed or broken. Depth is tonal and hairline-first; the three floating layers (composer, menus, dialogs) get one soft shared shadow.

The confirmed anti-reference is the warm cream, serif and terracotta look most AI chat tools ship. The mark is Lintel (see `BRAND.md`), which also pulses as the streaming indicator.

**Key Characteristics:**
- Monochrome ink on white (or bone on near-black); no hue on any control fill except destructive red.
- 1px hairlines in two weights (`line`, `line-strong`) carry all structure.
- Geist Sans with stylistic set `ss01` everywhere; Geist Mono for code and model names.
- Reading column of 768px, replies set at 15px / 1.75.
- Tight radii (8px controls, 10px floating panels, 14px composer and bubble); pills only for starter chips.
- Motion is small and functional: 150ms hover fades, a 220ms sidebar collapse, one pulsing streaming indicator (static under reduced motion).

## Colors

A strict neutral greyscale per theme, with one blue reserved for signal and one red reserved for destruction.

### Primary
- **Ink** (`text`, dark `text-dark`): body text, primary buttons, the send button, the New chat dot and the key avatar. Ink is the accent; `--accent` is an alias of it in both themes.
- **Graphite Press** (`accent-strong`, dark `accent-strong-dark`): the hover state of the send button only.

### Secondary
- **Signal Blue** (`blue`, dark `blue-dark`): links in replies, the 2px focus ring, and text selection (24% mix). `--link` is an alias of it.

### Tertiary
- **Alarm Red** (`danger`, dark `danger-dark`): the destructive dialog button, the Delete menu item, the hovered trash icon in Recents.
- **Alarm Wash / Alarm Text** (`danger-bg`, `danger-text` and dark variants): the inline error banner inside the composer.

### Neutral
- **Paper** (`bg`): the main canvas, dialogs, and the base of the scroll-edge fades.
- **Side Paper** (`side`): the sidebar, one step off the canvas so the panel reads without a heavy border.
- **Card** (`card`): composer, menus, inputs and secondary buttons; white in light, `#111111` in dark so floating layers lift tonally.
- **Bubble** (`bubble`): the user's message bubble.
- **Hover Wash** (`hover`): the single hover and active fill for rows, icon buttons, chips and menu items, and the disabled send fill.
- **Code Paper** (`code-bg`): code blocks and inline code.
- **Hairline / Strong Hairline** (`line`, `line-strong`): dividers, panel borders, table rules; the strong step for input and composer borders and table heads.
- **Muted Grey** (`muted`): secondary text, placeholders, idle icons, the Recents label.
- **Faint Grey** (`faint`): disabled icons and scrollbar hover only; never body copy.

### Named Rules
**The Ink Is The Accent Rule.** Primary actions are filled with ink (`text`) and labelled in `bg`; there is no brand hue. A primary control that is not ink is wrong.

**The Blue Is Signal Rule.** Blue appears only on links, the focus ring and selection. It never fills a button, marks a status, or decorates.

**The Red Means Gone Rule.** Red is spent only on actions that destroy (delete) and on error messages.

## Typography

**Display Font:** Geist (with Segoe UI, system-ui)
**Body Font:** Geist (with Segoe UI, system-ui)
**Label/Mono Font:** Geist Mono (with Consolas, ui-monospace)

**Character:** One grotesque in four weights does all the talking; tight negative tracking on headings gives the Vercel precision, and the mono face marks everything that is code or a model identifier. Both are self-hosted variable fonts (OFL) with `font-display: swap`, and `ss01` is set globally.

### Hierarchy
- **Display** (600, clamp(26px, 3.2vw, 32px), 1.15, -0.035em): the empty-state greeting beside the mark. Nothing else.
- **Headline** (600, 18px, 1.2, -0.025em): dialog titles.
- **Title** (600, 16px, 1, -0.03em): the Lumen wordmark.
- **Body Reading** (400, 15px, 1.75): assistant replies; reply headings are 600 at 1.4em / 1.2em / 1.05em with -0.025em tracking, bold is 650. The composer textarea is also 15px.
- **Body** (400, 14px, 1.5): the UI default, user bubbles, dialog inputs, nav rows. Chat titles and buttons step to 500, the active chat to 600.
- **Body Small** (13px): chat list items, chips, model button, error banner, dialog labels (600).
- **Label** (500, 12px, muted): sidebar section label, model descriptions, helper text under inputs. Sentence case, no tracking.
- **Code** (Geist Mono 13px / 1.55): code blocks; inline code is 0.86em mono.
- **Mono Label** (Geist Mono 12px): code-block language label and the per-reply model tag; the model name in the composer is mono at 13px.

### Named Rules
**The Mono Means Machine Rule.** Geist Mono is used only for code, model names and language labels. Human copy is always Geist Sans.

**The Negative Tracking Rule.** Every heading at 16px or above tracks between -0.025em and -0.035em; body text keeps default tracking.

## Layout

A two-pane desktop window. The sidebar is 272px, collapsing to a 56px icon rail (220ms, `cubic-bezier(0.2, 0.8, 0.2, 1)`), with its labels hidden. The main pane has a 44px draggable header holding the centered chat title, a scrolling thread, and a docked composer.

The thread is a centered column of max 768px with 28px side gutters (20px top, 32px bottom). The composer card is max 712px, inset 28px from the sides and 18px from the bottom. User turns sit left-aligned at up to 88% width with 30px above; assistant turns follow 18px below. In the empty state the header content hides, the greeting and mark sit centered just above the composer (-6vh nudge), and four starter chips wrap centered 16px below it.

Spacing is a small set of steps: 2px between action icons, 6px for tight gaps, 8px between buttons and chips, 10px inside rows and menus, 16px for block padding, 28px for page gutters. Below 700px the gutters drop to 16px and the chat title left-aligns.

Scroll edges fade into the canvas: a 20px fade under the header and a 24px fade above the composer, both `bg` to transparent. Scrollbars are 10px with a 4px-wide `line-strong` thumb.

### Named Rules
**The Reading Column Rule.** Replies never run wider than 768px and never tighter than 1.75 line-height. Reading comes first.

## Elevation & Depth

Flat and tonal by default. Structure comes from 1px hairlines and from tonal steps (sidebar `side` behind `bg`, `card` floating over `bg`). One shared shadow lifts the three floating layers: the composer, popover menus, and dialogs. Dialogs add a black scrim (40% light, 60% dark).

### Shadow Vocabulary
- **Float, light** (`box-shadow: 0 1px 2px rgb(0 0 0 / 0.04), 0 4px 14px -4px rgb(0 0 0 / 0.08)`): composer, menus, dialogs.
- **Float, dark** (`box-shadow: 0 1px 2px rgb(0 0 0 / 0.5), 0 8px 24px -8px rgb(0 0 0 / 0.7)`): the same layers in dark mode.
- **Inset hairline** (`box-shadow: inset 0 0 0 1px var(--line-strong)`): the focused sidebar search row.

### Named Rules
**The Three Floaters Rule.** Only the composer, menus and dialogs cast a shadow. Rows, chips, bubbles, code blocks and buttons stay flat.

## Shapes

Small, consistent radii and 1px borders. Controls (icon buttons, nav rows, send, model button, menu items) use 8px; dialog fields, dialog buttons and Recents rows use 9px. Floating panels and containers (menus, code blocks, error banner, profile row) use 10px; dialogs 12px; the composer and the user bubble 14px. Inline code uses 5px and the code-copy button 6px. Starter chips are full pills (999px); the New chat dot and the key avatar are circles. The mark is a filled dot with two opposed quarter arcs, drawn at 2.2px stroke. Icons are inline SVG line icons at 1.6px stroke with round caps and joins, 18px default, 14-16px in dense spots.

## Components

### Buttons
Quiet, exact, and monochrome.
- **Shape:** gently rounded: 9px for 36px dialog buttons, 8px for 32px square icon and send buttons.
- **Primary:** ink fill, `bg` label, 500 weight, 0 16px padding; hover drops to 0.88 opacity.
- **Secondary:** `card` fill with a `line-strong` 1px border; hover takes the Hover Wash.
- **Danger:** Alarm Red fill and border, white label in light and near-black in dark; hover 0.88 opacity.
- **Icon button:** transparent, muted icon; hover fills Hover Wash and the icon goes to ink.
- **Focus:** every control shows the global 2px Signal Blue outline at 2px offset.

### Send Button (signature)
A 32px ink square with an up arrow (2.2px stroke); hover goes to Graphite Press. Disabled it becomes Hover Wash with a Faint Grey arrow. While streaming it turns into a stop control.

### Chips
- **Style:** pill (999px), 34px tall, 1px Hairline border, muted 13px label with a 16px icon, fill at 40% `card`.
- **State:** hover takes Hover Wash, ink text and the strong hairline. Shown only in the empty state.

### Cards / Containers
- **Composer:** `card` fill, 1px `line-strong` border, 14px radius, Float shadow. On focus the border darkens to a 22% ink mix. Textarea 15px with 16px 18px padding, grows to 260px; the tool row right-aligns the mono model picker and the send button.
- **Code block:** `code-bg` fill, 1px Hairline border, 10px radius; a header row with the mono language label and a Copy button, divided by a hairline; 13px mono body at 14px 16px padding.
- **User bubble:** `bubble` fill, 14px radius, 9px 15px padding, no border.

### Inputs / Fields
- **Style:** `card` fill, 1px `line-strong` border, 9px radius, 8px 11px padding, 14px text.
- **Focus:** border turns ink; no glow.
- **Search row:** borderless inside the sidebar; on focus it gains `card` fill and an inset strong hairline.

### Navigation
- **Sidebar rows:** 36px tall, 8px radius, 18px icon with 10px gap; hover is Hover Wash. New chat is 600 weight with a 22px ink circle holding the icon.
- **Recents:** 13px items, single-line with ellipsis; hover and active share Hover Wash, active is 600. A delete icon fades in on hover and turns red on its own hover.
- **Profile row:** a 30px ink avatar with the key icon, name in 600 13px, state in 12px muted.
- **Chat header:** centered 500-weight title button with a chevron, opening a 10px-radius menu (Rename, Delete in red). Rename swaps it for a centered inline input.

### Menus
`card` fill, 1px Hairline border, 10px radius, 5px padding, Float shadow; items are 8px-radius rows with icon and label, Hover Wash on hover and keyboard focus. The model menu is 290px wide with name (600) and muted description per option and a check on the selected one.

### Reply Actions
Copy and retry as 30px icon buttons under each assistant reply, followed by the mono model tag. They fade in (150ms) on hover, stay visible on the latest reply, and hide while streaming. While a reply streams, the mark pulses (1.4s) as the loader; it stops under reduced motion.

## Do's and Don'ts

### Do:
- **Do** fill every primary action with ink (`text`) and label it in `bg`, in both themes.
- **Do** use 1px hairlines (`line`, `line-strong`) for structure before reaching for tone or shadow.
- **Do** keep the Float shadow to the composer, menus and dialogs.
- **Do** set replies at 15px / 1.75 inside the 768px column.
- **Do** use Geist Mono for code, model names and language labels, and Geist Sans for everything else.
- **Do** use Hover Wash as the one hover and active fill for rows, chips, icon buttons and menu items.
- **Do** define every new color as a custom property with a dark-mode value in the `prefers-color-scheme` block.
- **Do** respect `prefers-reduced-motion`: the loader and sidebar transition switch off.

### Don't:
- **Don't** introduce warm cream backgrounds, serif display type or terracotta accents.
- **Don't** use blue for anything but links, focus and selection.
- **Don't** use decorative gradients; the only gradients are the `bg`-to-transparent scroll-edge fades.
- **Don't** add shadows to rows, chips, bubbles or buttons.
- **Don't** use Faint Grey for readable text; it is for disabled glyphs only.
- **Don't** use any provider's name, logo or marks as Lumen's identity; the mark is Lintel.
