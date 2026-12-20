# aimRituals — Production Brand Assets

This pack is rebuilt from the two supplied aimRituals reference images. The emblem geometry and the custom `aimRituals` wordmark have been traced into clean vector paths so the key silhouette, proportions, and two-tone treatment stay consistent across exports.

## Contents

### `svg/` — scalable vector masters
- `aimrituals-emblem.svg` — primary violet-gradient emblem.
- `aimrituals-emblem-white.svg` — white emblem for dark surfaces.
- `aimrituals-emblem-purple.svg` — flat violet emblem.
- `aimrituals-wordmark.svg` — outlined two-tone wordmark.
- `aimrituals-wordmark-white.svg` — outlined white wordmark.
- `aimrituals-primary-horizontal.svg` — emblem + wordmark + tagline.
- `aimrituals-primary-horizontal-white.svg` — white horizontal lockup.
- `aimrituals-primary-stacked.svg` — centered emblem + wordmark + tagline.
- `aimrituals-app-icon.svg` and `aimrituals-app-icon-mono.svg` — vector app icon artwork.

The emblem and wordmark are paths, not live font text. The tagline in the lockups is also converted to vector outlines, so the lockups do not depend on a font being installed.

### `png/` — transparent logo exports
Large transparent PNG exports for the emblem, wordmark, and lockups. Use the SVG masters whenever the target application supports SVG.

### `app-icons/` — launcher and favicon exports
- Color and monochrome square app icons at 1024, 512, 256, 128, 64, and 32 pixels.
- `aimrituals-favicon.ico` for browser favicon use.

The app icons are full-bleed square images. They do not have transparent rounded corners; let iOS, Android, Windows, or the target platform apply its own icon mask.

### `preview/`
- `aimrituals-brand-preview.png` — visual overview of the exported identity.

## Brand colors

| Token | Hex |
|---|---|
| Background | `#0B0812` |
| Primary violet | `#A855F7` |
| Deep violet | `#6D28D9` |
| Lavender | `#E9C7FF` |
| Soft white | `#F4F1FA` |

## Recommended usage

- Product header / website: `aimrituals-primary-horizontal.svg`
- Splash screen / centered presentation: `aimrituals-primary-stacked.svg`
- Small interface mark / avatar: `aimrituals-emblem.svg`
- Dark-background monochrome: `aimrituals-emblem-white.svg` or `aimrituals-primary-horizontal-white.svg`
- Desktop / mobile launcher: use the matching PNG size in `app-icons/`
- Browser favicon: `app-icons/aimrituals-favicon.ico`

## Notes

- The SVGs are vector artwork and can be opened in Figma, Illustrator, Inkscape, or a browser.
- Transparent logo PNGs are intended for placing over a background. The app-icon PNGs include their own dark background.
- The visual source files were raster references, so the production vectors are carefully traced reconstructions rather than the original designer's native source file.
