# Shortcnt visual identity

**Ocaso** is the Shortcnt brand palette. Use [palette.toml](palette.toml) for the exact sRGB values and [shortcnt-ocaso.png](shortcnt-ocaso.png) for the original curve and grain.

<img src="shortcnt-ocaso.png" width="370" alt="Coral fades through violet and plum to a near-black base.">

## Background and contrast

| Role | Color | Hex | Placement |
| --- | --- | --- | --- |
| `brand-highlight` | Coral | `#FFAC89` | Top edge, behind the dark title and language selector |
| `brand-transition` | Violet | `#695183` | Soft transition below the coral |
| `brand-midpoint` | Plum | `#281E38` | Middle, behind the white logo |
| `brand-shadow` | Aubergine | `#1D1728` | Lower area, behind messages and actions |
| `brand-base` | Night | `#15121C` | Bottom edge, behind the version |

The original background is 988 × 828 px, twice the reference installer size of 494 × 414. Keep the coral at the top and the white wordmark in the dark area. Render the logo, labels and controls separately so the artwork can be reused across languages and platforms.

### Interface colors

Use `border-base` for standard borders. Focused fields keep their background and use a solid `border-focus` mixed from 85% `border-base` and 15% white in sRGB.

| Role | Purpose | Dark | Light |
| --- | --- | --- | --- |
| `surface-input` | Message field background | `#1B1C21` | `#FBFBFD` |
| `border-base` | Panels, controls, keycaps and dividers | `#31333B` | `#D9DEE4` |
| `border-focus` | Focused fields | `#505259` | `#DFE3E8` |
| `accent` | Selected actions and indicators | `#D4BAF3` | `#695183` |
| `surface-selected` | Selected rows and active controls | `#423254` | `#EAE6EF` |

The dark accent uses Ocaso violet at 83% lightness in OKLCH. The selected background mixes 40% violet with plum in the dark theme and 14% violet with white in the light theme.

## Logo

| Surface | Full logo | Standalone icon |
| --- | --- | --- |
| Ocaso or dark | [White](shortcnt-mono-dark.svg) | [White keycap](shortcnt-keycap-mono-dark.svg) |
| Light | [Ink](shortcnt-mono-light.svg) | [Ink keycap](shortcnt-keycap-mono-light.svg) |

Keep the keycap interior transparent. Its top face, outline and lettering share one color. Reserve the gradient for backgrounds. The older violet and pink keycaps are design references.

## Launcher icons

Use 14 × 14 px for all Hairline controls and indicators, including favorite stars and pins. Keep the existing button hit areas. Papirus results and their Windows fallback images share a 26 × 26 px slot to keep applications, files and folders aligned.

## Result badges

Show the pinned state and the result type in separate badges. Use the accent color and pin icon for the pinned state and a neutral background for the type. Separate labels with spacing and avoid dots as dividers.

Use the same 20 px `keycap` component in results, settings and footers. Keys use Geist Mono and share the 11 px text size of result badges. For combinations, place a plus sign between separate keys with a 3 px gap on each side.

## GitHub

The repository README uses the light and dark monochrome logos. For links shared outside GitHub, upload [shortcnt-social-preview.jpg](shortcnt-social-preview.jpg) under **Settings → General → Social preview**. The 1280 × 640 image uses the white logo over Ocaso.

## Installer title and language

Use **Instalador Shortcnt** in Spanish and **Shortcnt installer** in English on every platform. Keep the operating system and architecture in the package description. Show the version below the primary action.

Place the title at the top left and the language selector beside the close button. List each language by its own name, **Español** and **English**. Use the same window for the initial action, progress and completion. Keep the monochrome logo centered above the message.
