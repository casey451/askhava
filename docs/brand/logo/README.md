# Laftly logo files

The logo is an L made from two notched timbers with a stepped gap where they lock: a laft joint. `../BRAND.md` has the name story and the slogan rules.

These files are redrawn from `docs/design/brand/mark.svg`, which was traced from a picture and had hundreds of tiny straight edges. The new drawing has the same shape and proportions with true curves, so it stays smooth at any size. All text is outlined: no font is needed to open them.

## Which file to use

| For | File |
|---|---|
| Most things, on white or a light color | `svg/laftly-logo-color.svg` |
| On dark green, dark photos or dark shirts | `svg/laftly-logo-reversed.svg` (white, clear background) |
| One-color printing, stamps, engraving | `svg/laftly-logo-black.svg` |
| Narrow or square spaces | `svg/laftly-logo-stacked-*.svg` |
| Logo with the slogan | `svg/laftly-logo-slogan-*.svg` |
| The symbol alone | `svg/laftly-mark-*.svg` |
| The name alone | `svg/laftly-wordmark-*.svg` |
| App icons and social profile pictures | `svg/laftly-app-icon*.svg`, `png/laftly-app-icon*.png` |
| Link preview picture, 1200 by 630 | `svg/laftly-share-image.svg`, `png/laftly-share-image.png` |
| Browser tab icon | `png/favicon.ico` |
| A sign, shirt or print shop | `pdf/` (vector) |

SVG and PDF are vectors and scale to any size. PNG is for places that take only pictures.

## Colors

| Name | Hex | RGB | Use |
|---|---|---|---|
| Evergreen | `#245849` | 36, 88, 73 | the mark, icon background |
| Ink | `#1E2926` | 30, 41, 38 | the name and slogan |
| Ivory | `#F7F5F0` | 247, 245, 240 | page and share image background |

Print shops match ink to a swatch: ask for a proof against the hex value. No Pantone match has been chosen.

## Rules

- Leave clear space around the logo at least as wide as the gap between the mark and the name.
- Smallest sizes: the logo 90 px or 1 inch wide; the logo with slogan 200 px or 2 inches wide; the mark alone 16 px.
- Don't recolor, stretch, tilt, outline or add a shadow, and don't close the gap in the joint. The gap is the point.
- Type: the name is DM Sans Bold, the slogan is Gelasio Medium. Both are free under the Open Font License; files and licenses are in `docs/design/fonts/`.

## Rebuilding

`build.py` draws every file from one set of points. To change the slogan, edit `slogan.txt`, then:

    pip install fonttools brotli skia-pathops pillow cairosvg
    python3 docs/brand/logo/build.py

The live site still serves `app/site/static/brand/`. Those files change only when the site copy task in `../WEBSITE_COPY.md` runs.
