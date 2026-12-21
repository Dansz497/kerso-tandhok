# Design System Specification — Nutrition-Forward F&B Commerce

> **Reference Provenance**
> - **Source:** [Swiggy iOS Screen (EatRight) on Mobbin](https://mobbin.com/screens/08eaea13-46d2-4eff-9f3a-a5da4c0b9995?content_type=screens&q=fnb)
> - **Screen ID:** `08eaea13-46d2-4eff-9f3a-a5da4c0b9995` (includes 3.0s animated hero & dock-tile loop)
> - **Platform & Canvas:** iOS Mobile (`393 × 852 pt` logical / `1180 × 2556 px` at `@3x`, iPhone 15/16 Pro)
> - **Category:** Food & Drink / Health-Forward On-Demand Delivery

---

## 1. Visual Theme & Design Philosophy

This design system uses a **dual-polarity visual architecture** to balance brand excitement with fast transactional scanning:

1. **Atmospheric Gamified Hero (Top ~34% of viewport):** A rich, deep royal-violet stage (`#1C004D` → `#3F1A9D`) anchors the top of the screen with playful 3D pill-shaped mascots, subtle ambient sparkles, and a docked promotional strip. This creates immediate emotional identity and differentiates a curated health vertical from generic food listings.
2. **Clinical-Clean Merchandising Surface (Bottom ~66% of viewport):** Immediately below the promo strip, the canvas snaps abruptly to crisp pure white (`#FDFEFE` / `#FFFFFF`) with zero heavy card containers. Food photography, nutrition macros, prices, and green `ADD` actions carry all the visual weight.
3. **Nutrition-First Scanning Hierarchy:** Nutritional signals are treated as first-class commercial metadata, never buried in fine print:
   - **Macro-range filter** (`15-30 GRAM` | `30-45 GRAM` | `45+ GRAM`) sits immediately below the section title in a tactile pill segmented control.
   - **Shield-shaped claim badges** (`HIGH PROTEIN`, `NO MAIDA`) sit directly on the food photo's top-right corner, visually balanced against bold white discount callouts on the bottom-left.
   - **Warm amber macro callouts** (`22g protein • 443 kcal`) sit directly beneath the dish title so users scan protein and calories before price.
4. **High-Velocity Mobile Ergonomics:** A 2-card-plus-peek horizontal carousel, crisp white elevated `ADD` buttons with emerald labels, and a 6-slot docked bottom bar (combining core navigation with a gamified promo tile) optimize for one-handed thumb browsing and instant cart conversion.

---

## 2. Color Palette & Semantic Tokens

All primary values below are pixel-sampled directly from the reference `@3x` screen (`1180 × 2556 px`). Where a vibrant brand color sits between WCAG AA Large (`3:1`) and AA Normal (`4.5:1`), an accessible text alternative is noted.

### 2.1 Hero & Promotional Gradient Spectrum

| Semantic Token | Hex | Visual Role & Usage |
| :--- | :--- | :--- |
| `--hero-bg-deep` | `#1C004D` | Hero backdrop top & left base (deep midnight violet) |
| `--hero-bg-mid` | `#1F0650` | Hero mid-surface behind typography lockup |
| `--hero-bg-glow` | `#3A2361` | Ambient radial spotlight glow behind 3D mascots |
| `--hero-control-bg` | `#130136` | Circular translucent-feel backdrop for Back & Search icons (~70% opacity feel) |
| `--hero-subtitle` | `#9686B3` | Muted lavender-gray secondary copy over dark violet (`5.30:1` AA) |
| `--promo-strip-start` | `#522EBD` | Left edge of docked co-brand promo banner linear gradient |
| `--promo-strip-mid` | `#3F1A9D` | Center stop of docked promo banner gradient |
| `--promo-strip-end` | `#2D067D` | Right edge of docked promo banner gradient |
| `--promo-strip-text` | `#F3E4FF` | Soft lavender-white promo strip copy (`9.40:1` AAA on `#3F1A9D`) |
| `--promo-arrow-bg` | `#5B399C` | Circular arrow button fill on right edge of promo strip |
| `--promo-coin-gold` | `#FABA39` | Gold reward coin fill (`#FAE267` highlight, `#BD7E20` currency glyph) |

### 2.2 Surface, Border & Neutral Hierarchy

| Semantic Token | Hex | Visual Role & Usage |
| :--- | :--- | :--- |
| `--surface-canvas` | `#FDFEFE` | Primary merchandising canvas & docked bottom nav background |
| `--surface-card` | `#FFFFFF` | Elevated surfaces: active segmented pill thumb, `ADD` CTA button |
| `--surface-segment-track` | `#F0EFF7` | Subtle lavender-tinted cool gray track for segmented filter (ties back to hero violet) |
| `--border-control` | `#DADADC` | `1pt` crisp outline on elevated white `ADD` buttons |
| `--border-divider` | `#E4E4E6` | `1pt` subtle horizontal separator above merchant & ETA footer |
| `--nav-shadow-edge` | `#EFEFF0` | Top edge tint of the soft upward shadow above bottom tab bar |
| `--text-primary` | `#191A1E` | High-contrast section headers (`17.21:1` AAA) |
| `--text-strong` | `#404247` | Dish titles, prices, inactive segmented filter labels (`9.95:1` AAA) |
| `--text-muted` | `#696A6C` | Merchant name, delivery ETA, inactive bottom tab labels (`5.36:1` AA) |
| `--icon-inactive` | `#909091` | Outlined inactive icons in bottom navigation bar |

### 2.3 Brand, Commerce & Semantic Accents

| Semantic Token | Hex | Visual Role & Usage | Contrast / Accessibility Note |
| :--- | :--- | :--- | :--- |
| `--accent-action` | `#21A373` | `ADD` button label, active segmented pill text, rating star/text | `3.17:1` on `#FDFEFE` (AA Large/UI). Use `--accent-action-accessible` (`#117A5B`, `5.25:1`) for strict AA body text |
| `--accent-action-deep` | `#138866` | FSSAI Veg icon frame & dot; higher-contrast rating text | `4.38:1` on `#FDFEFE`; `4.12:1` on `#E1FDF3` (use `#0F7356` for `5.42:1` AA on mint) |
| `--surface-rating-mint` | `#E1FDF3` | Soft mint pill background for star rating (`#D0FBEB` subtle gradient/tint) | Pairs with `#138866` / `#0F7356` text |
| `--accent-macro-amber` | `#CC7E0A` | Nutrition macro line (`22g protein • 443 kcal`) | `3.17:1` on `#FDFEFE`. Use `#A86400` (`4.63:1`) where strict AA normal-text compliance is required |
| `--brand-nav-active` | `#FB5009` | Active bottom tab icon, `"NEW"` badge fill, active tab label | `3.32:1` on `#FDFEFE` (passes 3:1 UI; reinforced with filled icon + bold text; use `#C93D00` `5.01:1` for strict AA small text) |
| `--semantic-nonveg` | `#D5424B` | FSSAI Non-Veg dietary icon frame & triangle | `4.41:1` on `#FDFEFE` |
| `--semantic-urgent-red` | `#F62E41` | Micro speed-badge pill (`15 MIN` on Bolt tab) with `#FFFFFF` text | Paired with white ExtraBold text |
| `--promo-tile-top` | `#FC76B8` | Top highlight of bottom-right `Win ₹1000` dock tile gradient | Transitions through `#FC3D9C` to `#E7117A` (`4.41:1` with white bold copy) |
| `--promo-tile-mid` | `#FC3D9C` | Mid body of animated promo dock tile | Framed by warm yellow/gold border `#FAE267` / `#FABA39` |
| `--promo-tile-bottom` | `#E7117A` | Deep magenta bottom stop of promo dock tile | Anchors bottom contrast |

### 2.4 Nutrition Badge & 3D Mascot Palette

| Semantic Token | Hex | Visual Role & Usage |
| :--- | :--- | :--- |
| `--badge-protein-bg` | `#F4A2C4` | Rose-pink body of `HIGH PROTEIN` shield crest (`#FBC4D9` top sheen, `#EC90AF` edge) |
| `--badge-cap-ink` | `#050204` | Jet-black outline, icon glyph, and top header cap (`NO MAIDA`); `10.63:1` AAA on `#F4A2C4` |
| `--mascot-lowcal-bg` | `#B8E376` | Lime/pistachio 3D capsule mascot (`#CFF085` highlight, `#A5D661` mid, `#1D5120` ink) |
| `--mascot-protein-bg` | `#F6B3C8` | Bubblegum-pink focal mascot (`#EC90AF` shadow, `#571C32` deep maroon ink) |
| `--mascot-nosugar-bg` | `#BAD4E8` | Ice-blue capsule mascot (`#C7DDED` highlight, `#A4BFD4` shadow, `#26435A` navy ink) |

---

## 3. Typography & Hierarchy

### 3.1 Font Family Strategy

The reference uses a **friendly geometric sans-serif** (characteristic of Gilroy / Proxima Nova / Plus Jakarta Sans) paired with iOS system conventions for dense numeric metadata.

- **Primary UI & Display Stack (Web / Cross-Platform):** `'Plus Jakarta Sans', 'Gilroy', 'Inter', -apple-system, BlinkMacSystemFont, sans-serif`
- **Native iOS Alternative:** `SF Pro Rounded` (optional display/promo) + `SF Pro Display` / `SF Pro Text`
- **Numeric Discipline:** Apply `font-variant-numeric: tabular-nums` on **all prices, macro counts (`22g`, `443 kcal`), ratings (`4.0 (348)`), ETAs (`35-45 mins`), and discount overlays (`50% OFF`)** so horizontally adjacent cards align cleanly.

### 3.2 Type Scale

| Role | Size | Weight | Line Height | Tracking | Color Token | Reference Example |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Hero Brand Display** | `30–32pt` (`32px`) | `800–900` (ExtraBold/Black) | `1.10` (`35px`) | `-0.03em` | `#FFFFFF` | `EatRight` |
| **Hero Promo Headline** *(alt state)* | `22–24pt` (`24px`) | `800` (ExtraBold) | `1.18` (`28px`) | `-0.025em` | `#FFFFFF` | `EatRight to Win Upto ₹300` |
| **Hero Subtitle** | `13–14pt` (`14px`) | `400–500` (Regular/Medium) | `1.35` (`19px`) | `-0.005em` | `--hero-subtitle` (`#9686B3`) | `Meals with high protein, low cal and no added sugar` |
| **Offer Overlay Primary** | `18pt` (`18px`) | `800–900` (ExtraBold/Black) | `1.05` (`19px`) | `-0.02em` | `#FFFFFF` | `50% OFF` / `₹150 OFF` |
| **Section Heading** | `18pt` (`18px`) | `800` (ExtraBold) | `1.22` (`22px`) | `-0.02em` | `--text-primary` (`#191A1E`) | `Protein loaded dishes` |
| **Price Amount** | `15pt` (`15px`) | `700` (Bold) | `1.20` (`18px`) | `-0.01em` | `--text-strong` (`#404247`) | `₹269` *(currency symbol `11pt` top-aligned)* |
| **Dish Title** | `14–15pt` (`14.5px`) | `700` (Bold) | `1.25` (`18px`) | `-0.015em` | `--text-strong` (`#404247`) | `Paneer Paratha` |
| **Primary CTA (`ADD`)** | `14pt` (`14px`) | `800` (ExtraBold) | `1.00` (`14px`) | `+0.03em` | `--accent-action` (`#21A373`) | `ADD` |
| **Nutrition Macro Callout** | `13–14pt` (`13.5px`) | `700` (Bold) | `1.25` (`17px`) | `-0.01em` | `--accent-macro-amber` (`#CC7E0A`) | `22g protein • 443 kcal` |
| **Promo Strip Copy** | `13pt` (`13px`) | `500–600` (Medium/SemiBold) | `1.25` (`16px`) | `0em` | `--promo-strip-text` (`#F3E4FF`) | `How to win ₹300 and FITPASS 360` |
| **Segmented Filter Label** | `12–13pt` (`12.5px`) | `700–800` (Bold) | `1.00` (`13px`) | `+0.02em` | `#21A373` (active) / `#404247` (inactive) | `15-30 GRAM` |
| **Merchant & ETA Footer** | `12pt` (`12px`) | `500` (Medium) | `1.25` (`15px`) | `0em` | `--text-muted` (`#696A6C`) | `Paratha Galli` · `35-45 mins` |
| **Rating Pill Text** | `11pt` (`11px`) | `700` (Bold) | `1.00` (`11px`) | `0em` | `--accent-action` / `#138866` | `★ 4.0 (348)` |
| **Bottom Tab Label** | `11pt` (`11px`) | `500` / `700` (active) | `1.15` (`13px`) | `0em` | `#696A6C` / `#FB5009` | `EatRight` |
| **Offer Overlay Condition** | `10–11pt` (`10.5px`) | `700` (Bold) | `1.15` (`12px`) | `+0.01em` | `rgba(255,255,255,0.86)` | `ABOVE ₹299` |
| **Shield / Micro Badges** | `7–8pt` (`7.5px`) | `800–900` (ExtraBold/Black) | `1.00` (`8px`) | `+0.02em` | `#050204` or `#FFFFFF` | `HIGH PROTEIN`, `NO MAIDA`, `15 MIN`, `NEW` |

---

## 4. Layout, Spacing & Responsive Grid

### 4.1 Spacing Scale (4pt Base Unit)

| Token | Value | Primary Application |
| :--- | :--- | :--- |
| `--space-1` | `4pt` | Tight vertical coupling (dish title → macro line; segmented thumb inset `2–3pt`) |
| `--space-2` | `8pt` | Image bottom → dietary/rating row; divider → merchant footer; overlay badge corner inset |
| `--space-3` | `12pt` | Internal pill horizontal padding; icon-to-label gap inside promo banner |
| `--space-4` | `16pt` | Page horizontal margins (`left/right`), card-to-card gutter (`15–16pt`), section header → filter, filter → carousel |
| `--space-6` | `24pt` | Promo banner bottom → section heading; macro line → price/`ADD` row breathing zone |
| `--space-8` | `32pt` | Major section separation (`Protein loaded dishes` carousel → `What's on your mind?`) |

### 4.2 Vertical Screen Anatomy (`393 × 852 pt`)

```text
y = 0pt   ┌───────────────────────────────────────────────┐
          │ Status Bar Safe Area (~50pt)                  │
          │ Floating Circular Controls: [←]          [🔍] │  36×36pt @ y=50pt, inset 16pt
          │                                               │
          │ EatRight                  [3D Mascot Trio     │  Hero Stage: 0 → 248pt (h=248pt)
          │ Meals with high protein,   on Purple Stage]   │  Left 48% copy / Right 52% mascots
y = 248pt ├───────────────────────────────────────────────┤
          │ (₹) How to win ₹300 and FITPASS 360       (→) │  Promo Strip: 248 → 291pt (h=43pt)
y = 291pt ├───────────────────────────────────────────────┤
          │  ↑ 24pt top margin                            │
          │ Protein loaded dishes                         │  Section Heading @ y=315pt
          │  ↑ 16pt gap                                   │
          │ ┌──────────────┬──────────────┬─────────────┐ │
          │ │ 15-30 GRAM   │  30-45 GRAM  │  45+ GRAM   │ │  Segmented Pill: h=40pt, w=361pt
          │ └──────────────┴──────────────┴─────────────┘ │
          │  ↑ 16pt gap                                   │
          │ ┌──────────────┐ ┌──────────────┐ ┌───────    │  Horizontal Peek Carousel
          │ │ 1:1 Food Img │ │ 1:1 Food Img │ │ Peek      │  Card w=158pt, gutter=15–16pt
          │ │ [Shield]     │ │ [Shield]     │ │ (~31pt)   │  Img h=158pt (1:1)
          │ │ 50% OFF      │ │ ₹150 OFF     │ │           │
          │ └──────────────┘ └──────────────┘ └───────    │
          │ [●]  ★ 4.0(348)  [●]  ★ 4.4(394)  [▲]         │  Dietary + Rating Row
          │ Paneer Paratha   Paneer Tikka S…  Chick…      │  Dish Title (1 line)
          │ 22g protein • …  20g protein • …  26g p…      │  Macro Highlight (Amber)
          │                                               │  24pt vertical rhythm
          │ ₹269   [ ADD ]   ₹279   [ ADD ]   ₹200        │  Price + Elevated CTA (79×36pt)
          │ ───────────────  ───────────────  ───────     │  1pt hairline divider (#E4E4E6)
          │ Paratha… 35-45m  Subway  20-25m   badsh…      │  Merchant + ETA Footer
          │                                               │
          │ What's on your mind? (peeks under shadow)     │  Next section teaser
y = 764pt ├═══════════════════════════════════════════════┤  Upward ambient shadow (13pt fade)
          │ Food  Bolt  Gourmet  [EatRight] Reorder [Win] │  Docked Bottom Nav: h=88pt
y = 852pt └───────────────────────────────────────────────┘  (54pt content + 34pt home inset)
```

### 4.3 Horizontal Peek Carousel Geometry

- **Container:** Full-bleed horizontal scroll with `padding-inline: 16pt` and `scroll-snap-type: x proximity`.
- **Card Width Calculation (Mobile `393pt`):** `158pt` card width × 2 + `16pt` left margin + `15pt` gap 1 + `16pt` gap 2 = `363pt`, exposing **`~30pt` (~19%) of Card 3** at the right viewport edge. This peek proportion is intentional—it proves horizontal scrollability without pagination dots or arrows.

### 4.4 Responsive Cross-Platform Scaling (If Extended Beyond Mobile)

- **Compact Mobile (`360–430px`):** Exact reference spec — 2 visible cards + ~18–22% peek (`156–168px` cards), full-width 3-option segmented pill, 6-slot bottom tab bar.
- **Tablet (`768–1023px`):** Hero switches to centered max-width `720px` banner; carousel expands to 4 visible cards (`176px` wide) or a 3-column grid; segmented pill caps at `420px` width left-aligned beneath the section title.
- **Desktop Web (`≥1024px`):** Bottom tab bar migrates to a sticky top navigation bar (`64px` tall) with the promo tile rendered as a top-right pill CTA; hero stage uses a `1200px` centered container with `280px` height; dish cards arrange in a 4–5 column responsive grid (`gap: 20px`) with explicit left/right carousel buttons when horizontal.

---

## 5. Elevation, Borders & Corner Radius System

### 5.1 Corner Radius Scale

| Token | Radius | Applied Components |
| :--- | :--- | :--- |
| `--radius-xs` | `4pt` | FSSAI dietary icon outer square frame |
| `--radius-sm` | `6pt` | Rating badge pill (`★ 4.0 (348)`), micro status badges (`15 MIN`, `NEW`) |
| `--radius-md` | `10pt` | Elevated `ADD` button (`79 × 36 pt`) |
| `--radius-lg` | `12pt` | Bottom-right gamified promo dock tile (`Win ₹1000`) |
| `--radius-xl` | `16pt` | Square dish food photography container (`158 × 158 pt`) |
| `--radius-pill` | `9999px` | Segmented filter track, active filter thumb, circular Back/Search/Arrow overlay buttons |

### 5.2 Elevation & Border Tokens

The pure-white canvas relies on **borderless imagery + micro-elevated interactive targets** rather than boxed card borders:

- **Food Cards:** `0` outer border, `0` drop shadow on the card wrapper. Visual containment comes solely from the `16pt` rounded food photo and the clean bottom hairline (`1pt solid #E4E4E6`).
- **Active Segmented Pill Thumb:** `background: #FFFFFF`, `box-shadow: 0 2px 6px rgba(25, 26, 30, 0.08), 0 1px 2px rgba(25, 26, 30, 0.04)`.
- **`ADD` CTA Button:** `background: #FFFFFF`, `border: 1px solid #DADADC`, `box-shadow: 0 2px 5px rgba(25, 26, 30, 0.07)`. Gives a crisp, pushable tactile lift on a pure white page.
- **Docked Bottom Navigation Bar:** `background: #FDFEFE`, upward soft ambient elevation `box-shadow: 0 -6px 16px rgba(25, 26, 30, 0.06)` (visible as a smooth ~13pt gradient fade above `y = 764pt`).
- **Promo Dock Tile (`Win ₹1000`):** `1.5pt` luminous gold border (`#FAE267` → `#FABA39`) with outer soft warm glow `0 0 8px rgba(250, 186, 57, 0.45)`.

---

## 6. Component Specifications

### 6.1 Atmospheric Hero Stage & Floating Overlay Controls

- **Container:** Full-bleed width, `height: 248pt` (including iOS status bar safe area), background deep violet `#1C004D` with an off-center radial light bloom (`#3A2361` at 65% opacity behind the right-side mascot stage) and faint sparkle particles.
- **Floating Overlay Bar (`y = 50pt`, `padding-inline: 16pt`):**
  - Left: Back button (`36 × 36 pt` visual circle, `44 × 44 pt` tap target, `#130136` fill, `20pt` white arrow-left icon, `2pt` stroke).
  - Right: Search button (`36 × 36 pt` visual circle, `44 × 44 pt` tap target, `#130136` fill, `20pt` white magnifier icon, `2pt` stroke).
- **Split Content Composition (Lower ~60% of hero):**
  - **Left Column (~48% width, `16pt` left margin):** High-impact white title (`EatRight`) + 2-line muted lavender subtitle (`#9686B3`). In its animated alternate promo state, displays a small co-brand eyebrow (`Powered by FITPASS`) above a 2-line white promotional headline (`EatRight to Win Upto ₹300`).
  - **Right Column (~52% width, flush-right bleed):** Three 3D pill mascots standing on a soft matte-purple raised dais/pedestal (`#6C588E` top highlight edge).

### 6.2 Co-Brand Promotional Banner Strip

- **Dimensions:** Full width × `43pt` height, flush-attached directly beneath the hero stage (`border-radius: 0`).
- **Background:** `linear-gradient(90deg, #522EBD 0%, #3F1A9D 55%, #2D067D 100%)`.
- **Internal Layout:** `display: flex; align-items: center; justify-content: space-between; padding: 0 16pt; gap: 10pt`.
  - **Leading Asset:** `24 × 24 pt` 3D gold coin badge (`#FABA39` fill, `#FAE267` inner rim, `#BD7E20` currency glyph).
  - **Center Copy:** Single-line `13pt` `#F3E4FF` text with inline brand mark (`FITPASS 360`), vertically centered, `flex: 1`.
  - **Trailing Action:** `28 × 28 pt` circular icon button (`#5B399C` fill, crisp `14pt` white right arrow).

### 6.3 Section Header

- **Anatomy:** Single left-aligned bold display title (`Protein loaded dishes`), `18pt ExtraBold`, `#191A1E`, `padding-inline: 16pt`.
- **Vertical Rhythm:** `24pt` top margin from promo banner (or `32pt` from preceding carousel), `16pt` bottom margin to filter control or content list.

### 6.4 Segmented Pill Filter Control

- **Anatomy:** Full-width (`361pt` on `393pt` viewport) × `40pt` height horizontal pill container (`border-radius: 9999px`) holding 3 equal-width (`1fr`) segments (`15-30 GRAM`, `30-45 GRAM`, `45+ GRAM`).
- **Track Styling:** `#F0EFF7` fill, `2.5–3pt` inner padding.
- **Active Segment State:** Pure white `#FFFFFF` pill thumb (`height: 35pt`, `border-radius: 9999px`), subtle ambient shadow (`0 2px 6px rgba(25,26,30,0.08)`), uppercase `#21A373` `12.5pt ExtraBold` text.
- **Inactive Segment State:** Transparent background, uppercase `#404247` `12.5pt Bold` text.
- **Tap Target & A11y:** `role="tablist"` / `role="tab"` with `aria-selected`, minimum `40pt` visual height (`44pt` vertical hit slop).

### 6.5 Horizontal Dish Merchandising Card

Fixed `158pt` width on mobile (`393pt` viewport), stacked into **5 strictly ordered vertical zones**:

1. **Zone 1 — Square Food Photo (`158 × 158 pt`, `radius: 16pt`):**
   - `object-fit: cover`, warm appetizing editorial framing.
   - **Bottom Legibility Scrim:** `linear-gradient(180deg, rgba(0,0,0,0) 48%, rgba(0,0,0,0.78) 100%)` covering the lower half.
   - **Offer Overlay (bottom-left, `10pt` left/bottom inset):** Stacked uppercase discount headline (`50% OFF` / `₹150 OFF`, `18pt ExtraBold`, `#FFFFFF`, `text-shadow: 0 1px 3px rgba(0,0,0,0.35)`) + optional threshold subtitle (`ABOVE ₹299`, `10.5pt Bold`, `rgba(255,255,255,0.88)`).
   - **Nutrition Shield Crest (top-right, `8pt` inset):** Pointed shield silhouette (`~34pt` wide) in rose-pink (`#F4A2C4`) with `1.5pt` `#050204` border, flexed-bicep icon, and stacked `HIGH PROTEIN` micro-copy. Supports an optional black header cap (`#050204` fill, white `7pt ExtraBold` label like `NO MAIDA`) integrated seamlessly into the shield crown.
2. **Zone 2 — Dietary & Social Proof Row (`margin-top: 8pt`, `height: 18pt`):**
   - `display: flex; justify-content: space-between; align-items: center`.
   - **Left:** `16 × 16 pt` FSSAI dietary symbol (rounded `4pt` square, `1.5pt` stroke): Veg (`#138866` square + centered `7pt` circle) or Non-Veg (`#D5424B` square + centered filled triangle).
   - **Right:** Rating pill (`height: 18pt`, `padding: 0 6pt`, `border-radius: 6pt`, `#E1FDF3` fill) containing `9pt` filled emerald star + `11pt Bold` tabular rating & count (`4.0 (348)`).
3. **Zone 3 — Dish Title & Macro Highlight (`margin-top: 6pt`):**
   - **Dish Title:** `14.5pt Bold`, `#404247`, `white-space: nowrap; overflow: hidden; text-overflow: ellipsis` (strictly 1 line so all cards in the carousel share identical vertical geometry).
   - **Macro Line (`margin-top: 4pt`):** `13.5pt Bold`, `#CC7E0A` (or `#A86400` AA), single-line `XXg protein • XXX kcal` using a middle dot separator (`•`).
4. **Zone 4 — Pricing & Conversion Row (`margin-top: 24pt`, `height: 36pt`):**
   - `display: flex; justify-content: space-between; align-items: center`.
   - **Price (Left):** `₹` (`11pt Bold`, raised baseline) + digits (`15pt Bold`, `#404247`, `tabular-nums`).
   - **`ADD` CTA Button (Right):** `79 × 36 pt`, `#FFFFFF` fill, `1pt solid #DADADC`, `border-radius: 10pt`, soft shadow (`0 2px 5px rgba(25,26,30,0.07)`), centered `14pt ExtraBold` `#21A373` uppercase label.
   - **Interactive States:**
     - *Pressed:* `scale(0.96)`, background tints to `#F0FFF9`.
     - *In-Cart Stepper (`qty ≥ 1`):* Same `79 × 36 pt` footprint and radius; border shifts to `#21A373` (or solid `#21A373` fill with white text) showing `−  1  +` in `tabular-nums`.
     - *Disabled / Out of Stock:* `#F5F5F7` fill, `#DADADC` border, `#909091` label (`SOLD OUT`), shadow removed.
5. **Zone 5 — Merchant & ETA Footer (`margin-top: 6pt`):**
   - `1pt solid #E4E4E6` full-card-width hairline divider.
   - Metadata row (`margin-top: 8pt`): `display: flex; justify-content: space-between; gap: 6pt`, `12pt Medium` `#696A6C`. Left: merchant name (`Paratha Galli`, `Subway`, `text-overflow: ellipsis`). Right: `white-space: nowrap` delivery ETA (`35-45 mins`, `20-25 mins`).

### 6.6 Docked Bottom Navigation Bar & Promo Dock Tile

- **Container:** Fixed bottom bar, `height: 88pt` (`54pt` navigation row + `34pt` iOS safe-area inset), `#FDFEFE` fill, upward elevation shadow `0 -6px 16px rgba(25, 26, 30, 0.06)`.
- **Grid:** 6 evenly spaced slots across `393pt` (`5` standard navigation tabs + `1` gamified promotional tile on the far right).
- **Standard Navigation Tabs (`Food`, `Bolt`, `Gourmet`, `EatRight`, `Reorder`):**
  - Vertical stack: `24 × 24 pt` icon + `4pt` gap + `11pt` label.
  - **Inactive:** Outlined `1.5pt` stroke icon (`#909091`), Medium `#696A6C` label.
  - **Active (`EatRight`):** Filled brand-orange (`#FB5009`) icon + Bold `#FB5009` label.
  - **Micro-Badge Overlays:** Small pill overlaid at bottom edge of the icon (`15 MIN` in `#F62E41` on `Bolt`; `NEW` in `#FB5009` on `EatRight`, `7pt ExtraBold` `#FFFFFF`, `radius: 6pt`).
- **Gamified Promo Dock Tile (Far-Right Slot):**
  - Dimensions: `~62 × 50 pt`, `border-radius: 12pt`, vertical vibrant gradient (`#FC76B8` → `#FC3D9C` → `#E7117A`), `1.5pt` luminous gold border (`#FAE267` / `#FABA39`) with warm ambient outer glow.
  - Content: Bold centered stacked white copy (`Win` / `₹1000`) with animated white star/sparkle accents.

---

## 7. Motion & Micro-Interaction Choreography

Observed directly from the 3.0-second Mobbin screen recording (`animation_id: 6d510dd1-4bda-45c2-bf5b-3b1b7499960c`):

1. **Hero Dual-State Crossfade & Mascot Choreography (3.0s continuous loop):**
   - **0.0s – 1.2s (Value-Prop State):** Displays `EatRight` + subtitle while the 3D mascot trio stands upright on the purple stage with gentle idle breathing (`translateY(±2px)`) and twinkling background sparkles.
   - **1.2s – 1.5s (Transition):** Hero copy slides upward (`-8px`) and crossfades (`300ms cubic-bezier(0.22, 1, 0.36, 1)`) into the co-brand promo copy (`Powered by FITPASS` / `EatRight to Win Upto ₹300`). Simultaneously, the 3D mascots shift forward and crouch/bob energetically (`scale(1.06)`, subtle tilt) to draw visual attention.
   - **1.5s – 3.0s (Promo State):** Holds co-brand message before smoothly looping back.
2. **Promo Dock Tile Horizontal Flip / Ticker (`Win ₹1000` ↔ Flash Promo):**
   - Synced on a ~1.5s cadence inside the `Win ₹1000` tile: the stacked text slides horizontally out to the left while a vibrant pink lightning/flash emblem glides in from the right (`320ms cubic-bezier(0.4, 0, 0.2, 1)`), accompanied by subtle corner sparkle pulses (`opacity 0.4 → 1.0`).
3. **Segmented Pill Control Slide:**
   - Tapping a macro tier (`15-30 GRAM` → `30-45 GRAM`) animates the white pill thumb smoothly across the `#F0EFF7` track using a crisp spring (`stiffness: 420, damping: 32`, ~`220ms`), while dish cards cross-fade/stagger in (`180ms ease-out`).
4. **`ADD` Button Press & Stepper Morph:**
   - Tap feedback: `scale(0.96)` in `90ms`, rebounding cleanly as `ADD` morphs in-place into the `− 1 +` stepper (`200ms ease-out`) without shifting card layout.
5. **Reduced Motion Accessibility:**
   - Under `prefers-reduced-motion: reduce`, freeze the hero in its primary value-proposition state (`EatRight` + subtitle), pause the 3D mascot bobbing and dock-tile horizontal flip (keep static `Win ₹1000`), and convert spring transitions to `150ms` opacity fades.

---

## 8. Imagery, Mascot & Iconography Direction

- **Food Photography:**
  - Shot warm, saturated, and close-up (`1:1` square crop) so texture (golden crust, melted paneer, crisp greens) fills the frame.
  - Keep visual clutter away from the **top-right corner** (reserved for the Nutrition Shield crest) and **bottom-left corner** (reserved for the dark scrim + white offer text).
  - Both editorial warm-tabletop shots (Paratha) and clean bright-studio cutouts (Subway sandwich) work cleanly on the `#FDFEFE` canvas thanks to the `16pt` clip mask and standardized bottom gradient scrim.
- **3D Nutritional Mascots:**
  - Tactile matte-plastic/clay 3D capsule characters with glossy dark sunglasses, expressive cartoon arms/legs, and high-contrast monochrome badges printed across their torso (`LOW CAL` green, `HIGH PROTEIN` pink, `NO ADDED SUGAR` blue).
  - Lit with soft studio rim-lighting matching the violet hero ambiance so they pop cleanly off `#1C004D`.
- **Nutrition Shield Badges:**
  - Crest silhouette with crisp `#050204` stroke (`1.5pt`) ensures legibility over both bright white backgrounds and rich dark food photography without relying on drop shadows.
- **Iconography:**
  - Rounded geometric vector icons (`20–24pt`, `1.75–2pt` stroke width, rounded caps/joins).
  - Strict inactive-vs-active distinction in the bottom tab bar: outlined muted gray (`#909091`) when inactive, solid filled brand orange (`#FB5009`) when active.

---

## 9. Ready-to-Use Design Tokens (CSS Custom Properties)

```css
:root {
  /* === Hero & Promo Spectrum === */
  --hero-bg-deep: #1C004D;
  --hero-bg-mid: #1F0650;
  --hero-bg-glow: #3A2361;
  --hero-control-bg: #130136;
  --hero-subtitle: #9686B3;
  --promo-strip-gradient: linear-gradient(90deg, #522EBD 0%, #3F1A9D 55%, #2D067D 100%);
  --promo-strip-text: #F3E4FF;
  --promo-arrow-bg: #5B399C;
  --promo-coin-gold: #FABA39;
  --promo-coin-highlight: #FAE267;

  /* === Surfaces & Neutrals === */
  --surface-canvas: #FDFEFE;
  --surface-elevated: #FFFFFF;
  --surface-segment-track: #F0EFF7;
  --border-control: #DADADC;
  --border-divider: #E4E4E6;
  --text-primary: #191A1E;
  --text-strong: #404247;
  --text-muted: #696A6C;
  --icon-inactive: #909091;

  /* === Commerce, Dietary & Semantic Accents === */
  --accent-action: #21A373;
  --accent-action-aa: #117A5B;
  --accent-veg: #138866;
  --accent-nonveg: #D5424B;
  --surface-rating-mint: #E1FDF3;
  --text-rating-aa: #0F7356;
  --accent-macro-amber: #CC7E0A;
  --accent-macro-amber-aa: #A86400;
  --brand-nav-active: #FB5009;
  --brand-nav-active-aa: #C93D00;
  --badge-urgent-red: #F62E41;

  /* === Nutrition Shield & Mascots === */
  --badge-protein-pink: #F4A2C4;
  --badge-protein-highlight: #FBC4D9;
  --badge-ink: #050204;
  --mascot-lowcal: #B8E376;
  --mascot-protein: #F6B3C8;
  --mascot-nosugar: #BAD4E8;

  /* === Gamified Promo Dock Tile === */
  --promo-tile-gradient: linear-gradient(180deg, #FC76B8 0%, #FC3D9C 52%, #E7117A 100%);
  --promo-tile-border: #FAE267;

  /* === Photo Overlay Scrim === */
  --scrim-food-bottom: linear-gradient(180deg, rgba(0, 0, 0, 0) 48%, rgba(0, 0, 0, 0.78) 100%);

  /* === Typography === */
  --font-sans: 'Plus Jakarta Sans', 'Gilroy', 'Inter', -apple-system, BlinkMacSystemFont, sans-serif;

  /* === Spacing & Layout === */
  --space-1: 4px;
  --space-2: 8px;
  --space-3: 12px;
  --space-4: 16px;
  --space-6: 24px;
  --space-8: 32px;
  --card-width-mobile: 158px;
  --card-gutter: 16px;
  --bottom-nav-height: 88px;

  /* === Radii === */
  --radius-xs: 4px;
  --radius-sm: 6px;
  --radius-md: 10px;
  --radius-lg: 12px;
  --radius-xl: 16px;
  --radius-pill: 9999px;

  /* === Shadows === */
  --shadow-segment-thumb: 0 2px 6px rgba(25, 26, 30, 0.08), 0 1px 2px rgba(25, 26, 30, 0.04);
  --shadow-cta-add: 0 2px 5px rgba(25, 26, 30, 0.07);
  --shadow-bottom-nav: 0 -6px 16px rgba(25, 26, 30, 0.06);
  --shadow-promo-tile-glow: 0 0 8px rgba(250, 186, 57, 0.45);
}
```

---

## 10. Do's & Don'ts (Design Guardrails)

### Do
- **Maintain the hard contrast break** between the deep-violet atmospheric hero (`#1C004D` + `#3F1A9D` promo strip) and the crisp `#FDFEFE` pure-white commerce area—never muddy the white feed with tinted page backgrounds.
- **Keep dish cards borderless** on the outside; let the `16pt`-rounded square photograph, generous whitespace, and single bottom `#E4E4E6` divider define each card's footprint.
- **Preserve strict 1-line vertical alignment** across horizontally adjacent carousel cards (`1` line dish title, `1` line amber macro callout, `1` line price + `ADD`, `1` line merchant + ETA) so every `ADD` button aligns on the exact same horizontal axis.
- **Keep the ~20% peek of Card 3** visible in mobile horizontal carousels as a natural scroll affordance.
- **Apply `tabular-nums`** to all macros, prices, ratings, and delivery times.
- **Use the AA-darkened tokens** (`#117A5B`, `#0F7356`, `#A86400`, `#C93D00`) when deploying in environments requiring strict WCAG 2.1 AA (`≥ 4.5:1`) for small body copy.

### Don't
- **Don't wrap dish cards in gray boxes or heavy drop shadows**—that destroys the airy, gallery-clean food photography presentation.
- **Don't reuse `#FB5009` (active nav orange) for `ADD` buttons or macro text**—color roles are strictly partitioned: Emerald (`#21A373`) = Add/Active Filter/Rating, Amber (`#CC7E0A`) = Nutrition Macros, Orange (`#FB5009`) = Active Nav Tab, Violet (`#1C004D`–`#522EBD`) = Hero/Promo atmosphere, Magenta (`#FC3D9C`) = Gamified Reward Tile.
- **Don't place white discount text directly over food photos without the bottom dark gradient scrim** (`rgba(0,0,0,0.78)`), especially on bright/cream dishes like bread or paneer.
- **Don't crowd the card image with more than two overlays**—stick strictly to Top-Right (Nutrition Shield) and Bottom-Left (Offer Callout).
- **Don't animate all elements simultaneously at high frequency**—keep the hero and bottom-right promo tile loops calm and rhythmic (~1.5–3.0s cadence), and honor `prefers-reduced-motion`.
