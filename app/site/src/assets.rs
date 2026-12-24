//! The site's static files, compiled into the binary (WEB-001, SEC-013, T101, D-3106).
//!
//! The runtime image keeps only the built `.js` files (`Dockerfile`), so the stylesheet, and the
//! fonts and photos T166 and T216 add, live here as a fixed list of name, MIME type and bytes
//! (`include_bytes!`). A new file is one more [`Asset`] line in [`ASSETS`]; nothing is read from
//! disk at run time and no name outside the list is ever served.
//!
//! The fonts (T166, WEB-027, D-3331) are Gelasio 400 and 500 and DM Sans 400, 500 and 700, copied
//! from `docs/design/fonts/` (SIL Open Font License; the license texts sit beside the originals
//! there) and served at `/static/site/fonts/<name>` as `font/woff2`, so no page loads a font host.
//! T613 (D-4246, D-4807) adds Gelasio 500 italic for the one italic accent a page, the latin
//! subset of `@fontsource/gelasio@5.3.0` copied unchanged (the same OFL family and license text);
//! a test pins its served bytes to `docs/design/fonts/gelasio-latin-500-italic.woff2`.
//! T617 (D-4252, D-4863) adds DM Sans from one weight-axis variable file,
//! `fonts/dm-sans-latin-wght-normal.woff2` from `@fontsource-variable/dm-sans@5.3.0` copied
//! unchanged (36,932 bytes against 42,728 for the three static files; license text
//! `docs/design/fonts/OFL-DM-Sans-variable.txt`); the stylesheet's DM Sans faces all name it, and
//! the three static DM Sans files stay listed and served, unused by the stylesheet, because the
//! design-token suite requests each one. A test pins its served bytes to the `docs/design/fonts/` copy.
//!
//! The photos and the mark (T216, WEB-027, D-3331, D-4252) are the home hero, served through
//! `<picture>` as the phone strip `photos/hero-kitchen-phone.webp` and the tablet and desktop
//! `photos/hero-kitchen.webp` (no AVIF yet, D-4630), each 100 KB or less with no metadata, and the brand mark
//! `brand/mark.svg` (no `<title>`, no script), copied from `docs/design/`. They are concept
//! placeholders: licensed photos replace them at the same names and sizes before launch.
//!
//! The two head images (T615, WEB-027, D-4252) are `brand/touch-icon.png`, the mark on `canvas` at
//! 180 by 180, and `brand/share.png`, the 1200 by 630 share image (the mark, the wordmark and the
//! WEB-004 tagline on `canvas` in Gelasio and DM Sans, no photo), each rendered once from a local
//! page with Playwright and kept with no chunk but `IHDR`, `IDAT` and `IEND`, so no metadata.
//!
//! Caching (T616, WEB-030, D-4252): [`sha256`] hashes each listed file once, and the route's
//! strong `ETag` is its first 16 hex digits; [`Asset::cache_control`] gives the fonts a year as
//! `immutable` (a font's bytes are pinned by hash under its name in `tests/asset_cache.rs`, so
//! changed bytes need a new name), the stylesheet its one hour (D-3901) and the rest `no-cache`.

use std::fmt::Write as _;
use std::sync::LazyLock;

use sha2::{Digest, Sha256};

/// WEB-030: the fonts' cache: a year, never revalidated, safe only because each font's name is
/// pinned to its bytes (D-4252).
const FONT_CACHE: &str = "public, max-age=31536000, immutable";

/// WEB-030, A11Y-030, D-3901: the stylesheet's one-hour cache, never `no-cache`.
const STYLESHEET_CACHE: &str = "public, max-age=3600";

/// WEB-030, D-4252: the photos, the mark and the icons may change under the same name, so every
/// use revalidates (a 304 when unchanged).
const REVALIDATE: &str = "no-cache";

/// One file served at `/static/site/<name>`.
pub(crate) struct Asset {
    /// The file name after `/static/site/`.
    pub(crate) name: &'static str,
    /// The `Content-Type` it is served with.
    pub(crate) mime: &'static str,
    /// The file's bytes, compiled in.
    pub(crate) bytes: &'static [u8],
}

/// Every file the site serves (WEB-001: the daylight-and-evergreen stylesheet; WEB-027: its
/// self-hosted fonts, the hero photo crops, the mark, the touch icon and the share image).
const ASSETS: &[Asset] = &[
    Asset {
        name: "site.css",
        mime: "text/css; charset=utf-8",
        bytes: include_bytes!("../static/site.css"),
    },
    Asset {
        name: "fonts/gelasio-latin-400-normal.woff2",
        mime: "font/woff2",
        bytes: include_bytes!("../static/fonts/gelasio-latin-400-normal.woff2"),
    },
    Asset {
        name: "fonts/gelasio-latin-500-normal.woff2",
        mime: "font/woff2",
        bytes: include_bytes!("../static/fonts/gelasio-latin-500-normal.woff2"),
    },
    Asset {
        name: "fonts/gelasio-latin-500-italic.woff2",
        mime: "font/woff2",
        bytes: include_bytes!("../static/fonts/gelasio-latin-500-italic.woff2"),
    },
    Asset {
        name: "fonts/dm-sans-latin-400-normal.woff2",
        mime: "font/woff2",
        bytes: include_bytes!("../static/fonts/dm-sans-latin-400-normal.woff2"),
    },
    Asset {
        name: "fonts/dm-sans-latin-500-normal.woff2",
        mime: "font/woff2",
        bytes: include_bytes!("../static/fonts/dm-sans-latin-500-normal.woff2"),
    },
    Asset {
        name: "fonts/dm-sans-latin-700-normal.woff2",
        mime: "font/woff2",
        bytes: include_bytes!("../static/fonts/dm-sans-latin-700-normal.woff2"),
    },
    Asset {
        name: "fonts/dm-sans-latin-wght-normal.woff2",
        mime: "font/woff2",
        bytes: include_bytes!("../static/fonts/dm-sans-latin-wght-normal.woff2"),
    },
    Asset {
        name: "photos/hero-kitchen.webp",
        mime: "image/webp",
        bytes: include_bytes!("../static/photos/hero-kitchen.webp"),
    },
    Asset {
        name: "photos/hero-kitchen-phone.webp",
        mime: "image/webp",
        bytes: include_bytes!("../static/photos/hero-kitchen-phone.webp"),
    },
    Asset {
        name: "brand/mark.svg",
        mime: "image/svg+xml",
        bytes: include_bytes!("../static/brand/mark.svg"),
    },
    Asset {
        name: "brand/touch-icon.png",
        mime: "image/png",
        bytes: include_bytes!("../static/brand/touch-icon.png"),
    },
    Asset {
        name: "brand/share.png",
        mime: "image/png",
        bytes: include_bytes!("../static/brand/share.png"),
    },
];

/// Each listed file's SHA256 as 64 lowercase hex digits, in [`ASSETS`] order, computed once.
static DIGESTS: LazyLock<Vec<String>> = LazyLock::new(|| {
    ASSETS
        .iter()
        .map(|asset| {
            Sha256::digest(asset.bytes)
                .iter()
                .fold(String::with_capacity(64), |mut hex, byte| {
                    let _ = write!(hex, "{byte:02x}");
                    hex
                })
        })
        .collect()
});

impl Asset {
    /// WEB-030, D-4252, D-3901: the `Cache-Control` the file is served with: a year and
    /// `immutable` for a font, an hour for the stylesheet, `no-cache` for the rest.
    pub(crate) fn cache_control(&self) -> &'static str {
        if self.name.starts_with("fonts/") {
            FONT_CACHE
        } else if self.name == "site.css" {
            STYLESHEET_CACHE
        } else {
            REVALIDATE
        }
    }
}

/// The listed file called `name`, or `None` (the route answers 404).
pub(crate) fn find(name: &str) -> Option<&'static Asset> {
    ASSETS.iter().find(|asset| asset.name == name)
}

/// WEB-030, D-4252: the SHA256 of the listed file called `name` as 64 lowercase hex digits, or
/// `None` for an unlisted name.
pub(crate) fn sha256(name: &str) -> Option<&'static str> {
    let at = ASSETS.iter().position(|asset| asset.name == name)?;
    DIGESTS.get(at).map(String::as_str)
}

/// WEB-030, D-4252: every listed name in [`ASSETS`] order, so a test can hold the `fonts/`
/// names (each served a year as `immutable`) to the pinned set; test builds only.
#[cfg(test)]
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    ASSETS.iter().map(|asset| asset.name)
}

#[cfg(test)]
mod tests {
    use super::find;

    /// The four font files `site.css` names in its `@font-face` rules: Gelasio and the one
    /// variable DM Sans file (T617, D-4863).
    const FONTS: [&str; 4] = [
        "gelasio-latin-400-normal.woff2",
        "gelasio-latin-500-normal.woff2",
        "gelasio-latin-500-italic.woff2",
        "dm-sans-latin-wght-normal.woff2",
    ];

    /// The three static DM Sans files, listed and served but unused by the stylesheet (D-4863).
    const STATIC_DM_SANS: [&str; 3] = [
        "dm-sans-latin-400-normal.woff2",
        "dm-sans-latin-500-normal.woff2",
        "dm-sans-latin-700-normal.woff2",
    ];

    /// WEB-027: each font is listed as WOFF2 under `fonts/` and holds WOFF2 bytes; the stylesheet
    /// names the Gelasio files and the variable DM Sans file with a relative URL, so they load
    /// from the site, never a font host, and names no static DM Sans file (D-4252, D-4863).
    #[test]
    fn every_font_is_listed_as_woff2_and_named_by_the_stylesheet() {
        let css = std::str::from_utf8(find("site.css").expect("listed").bytes).expect("utf-8");
        for file in FONTS.iter().chain(&STATIC_DM_SANS) {
            let font = find(&format!("fonts/{file}")).expect(file);
            assert_eq!(font.mime, "font/woff2", "{file}");
            assert!(font.bytes.starts_with(b"wOF2"), "{file}");
            let named = css.contains(&format!("url(\"fonts/{file}\")"));
            assert_eq!(named, FONTS.contains(file), "{file}");
        }
        assert!(!css.contains("http"), "the stylesheet names no other host");
    }

    /// WEB-027, WEB-030, D-4252: the served variable DM Sans font is the reviewed file in
    /// `docs/design/fonts/`, byte for byte, exactly the 36,932 bytes D-4853 records, and no
    /// larger than the three static files together.
    #[test]
    fn the_variable_dm_sans_font_is_the_reviewed_file() {
        let served = find("fonts/dm-sans-latin-wght-normal.woff2").expect("listed");
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let reviewed =
            std::fs::read(root.join("docs/design/fonts/dm-sans-latin-wght-normal.woff2"))
                .expect("the reviewed font is in docs/design/fonts/");
        assert_eq!(served.bytes, reviewed.as_slice());
        assert_eq!(served.bytes.len(), 36_932, "the size D-4853 records");
        let statics: usize = STATIC_DM_SANS
            .iter()
            .map(|file| find(&format!("fonts/{file}")).expect(file).bytes.len())
            .sum();
        assert!(served.bytes.len() <= statics);
    }

    /// WEB-027, D-4246: the served italic accent font is the reviewed file in `docs/design/fonts/`,
    /// byte for byte.
    #[test]
    fn the_italic_font_is_the_reviewed_file() {
        let served = find("fonts/gelasio-latin-500-italic.woff2").expect("listed");
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let reviewed = std::fs::read(root.join("docs/design/fonts/gelasio-latin-500-italic.woff2"))
            .expect("the reviewed font is in docs/design/fonts/");
        assert_eq!(served.bytes, reviewed.as_slice());
    }

    /// WEB-001: the stylesheet is listed as CSS and holds the evergreen link colour.
    #[test]
    fn the_stylesheet_is_listed_as_css() {
        let css = find("site.css").expect("listed");
        assert_eq!(css.mime, "text/css; charset=utf-8");
        let text = std::str::from_utf8(css.bytes).expect("utf-8");
        assert!(text.contains("--evergreen: #245849"));
    }

    /// WEB-027, D-4252: each hero crop is listed with its image type, holds that format's bytes,
    /// is 100 KB or less and carries no Exif, XMP or other metadata chunk.
    #[test]
    fn every_photo_is_listed_small_and_without_metadata() {
        for (name, mime, magic) in [
            ("photos/hero-kitchen.webp", "image/webp", *b"WEBP"),
            ("photos/hero-kitchen-phone.webp", "image/webp", *b"WEBP"),
        ] {
            let photo = find(name).expect(name);
            assert_eq!(photo.mime, mime, "{name}");
            assert_eq!(photo.bytes[8..12], magic, "{name}");
            assert!(photo.bytes.len() <= 100 * 1024, "{name}");
            assert!(plain_webp(photo.bytes), "{name}");
        }
    }

    /// The four-byte little-endian length at `at` in `bytes`.
    fn length_at(bytes: &[u8], at: usize) -> Option<usize> {
        let word = bytes.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(u32::from_le_bytes(word)).ok()
    }

    /// Whether `bytes` are a WebP holding only image chunks to its last byte: no `EXIF`, `XMP ` or
    /// `ICCP` chunk, whose contents carry no name to search for.
    fn plain_webp(bytes: &[u8]) -> bool {
        const IMAGE: [&[u8]; 4] = [b"VP8 ", b"VP8L", b"VP8X", b"ALPH"];
        let mut at = 12;
        while at < bytes.len() {
            let Some(length) = length_at(bytes, at + 4) else {
                return false;
            };
            if !IMAGE.contains(&&bytes[at..at + 4]) {
                return false;
            }
            at += 8 + length + length % 2;
        }
        at == bytes.len() && length_at(bytes, 4) == Some(bytes.len() - 8)
    }

    /// A WebP file of `chunks`, each an even number of bytes.
    fn webp(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let size = |n: usize| u32::try_from(n).expect("small").to_le_bytes();
        let mut body = b"WEBP".to_vec();
        for (kind, bytes) in chunks {
            body.extend([kind.as_slice(), &size(bytes.len()), bytes].concat());
        }
        [b"RIFF".as_slice(), &size(body.len()), &body].concat()
    }

    /// WEB-027, L-2451: a made-up one-pixel WebP is plain; the same picture with an `EXIF` chunk
    /// (a made-up TIFF block with a GPS table, no text in it), an `XMP ` or an `ICCP` chunk, or with
    /// bytes after its end, is not.
    #[test]
    fn a_webp_with_any_metadata_chunk_is_refused() {
        let pixel = b"\x2f\0\0\0\x10\x07\x10\x11\x11\x88\x88\xfe\x07\0";
        let canvas = b"\x08\0\0\0\0\0\0\0\0\0";
        let tiff = b"II*\0\x08\0\0\0\x01\0\x25\x88\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0\
            \x01\0\x01\0\x02\0\x02\0\0\0N\0\0\0\0\0\0\0";
        let plain = webp(&[(b"VP8X", canvas), (b"VP8L", pixel)]);
        assert!(plain_webp(&plain));
        assert!(!plain_webp(&[plain, b"tail".to_vec()].concat()));
        for (kind, block) in [
            (b"EXIF", tiff.as_slice()),
            (b"XMP ", b"<x:xmpmeta/>"),
            (b"ICCP", b"fake"),
        ] {
            let file = webp(&[(b"VP8X", canvas), (b"VP8L", pixel), (kind, block)]);
            assert!(!plain_webp(&file), "{}", String::from_utf8_lossy(kind));
        }
    }

    /// WEB-027, D-3890: the mark is listed as SVG, is evergreen, and has no script, title or
    /// metadata.
    #[test]
    fn the_mark_is_a_plain_evergreen_svg() {
        let mark = find("brand/mark.svg").expect("listed");
        assert_eq!(mark.mime, "image/svg+xml");
        let text = std::str::from_utf8(mark.bytes).expect("utf-8");
        assert!(
            text.starts_with("<svg") && text.contains("id=\"mark\"") && text.contains("#245849")
        );
        assert!(plain_svg(text));
    }

    /// Whether `text` is an SVG of `svg` and `path` elements only, with no event attribute (after
    /// any white space and in any case) and no link.
    fn plain_svg(text: &str) -> bool {
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let flat = flat.to_lowercase();
        let name = |tag: &str| tag.split([' ', '>']).next().map(str::to_owned);
        let mut names = flat.split('<').skip(1).filter_map(name);
        names.all(|n| ["svg", "/svg", "path"].contains(&n.as_str()))
            && ![" on", "href"].iter().any(|gone| flat.contains(gone))
    }

    /// WEB-027, L-2452: a made-up mark is plain; with an event attribute after a line break or a
    /// tab, a link, a style block or any other element, it is not.
    #[test]
    fn an_svg_that_can_run_a_script_is_refused() {
        let mark = |attribute: &str, inside: &str| {
            format!("<svg xmlns=\"x\"{attribute}><path d=\"M0 0Z\"/>{inside}</svg>")
        };
        assert!(plain_svg(&mark("\n width=\"1\"", "")));
        for (attribute, inside) in [
            ("\nonload=\"x()\"", ""),
            ("\tonclick=\"x()\"", ""),
            (" ONLOAD=\"x()\"", ""),
            ("\nhref=\"x\"", ""),
            ("", "<script>x()</script>"),
            ("", "<style>path{}</style>"),
            ("", "<foreignObject/>"),
            ("", "<title>x</title>"),
        ] {
            let svg = mark(attribute, inside);
            assert!(!plain_svg(&svg), "{svg}");
        }
    }

    /// WEB-027, D-4252: the touch icon (180 by 180) and the share image (1200 by 630) are listed
    /// as PNG, hold PNG bytes of that size and carry no chunk but `IHDR`, `IDAT` and `IEND`.
    #[test]
    fn the_head_images_are_plain_pngs_of_their_size() {
        for (name, width, height) in [
            ("brand/touch-icon.png", 180_u32, 180_u32),
            ("brand/share.png", 1200, 630),
        ] {
            let image = find(name).expect(name);
            assert_eq!(image.mime, "image/png", "{name}");
            assert!(image.bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{name}");
            let size =
                |at: usize| u32::from_be_bytes(image.bytes[at..at + 4].try_into().expect("4"));
            assert_eq!((size(16), size(20)), (width, height), "{name}");
            assert_eq!(png_chunks(image.bytes), ["IHDR", "IDAT", "IEND"], "{name}");
        }
    }

    /// The distinct chunk kinds of a PNG, in first-seen order.
    fn png_chunks(bytes: &[u8]) -> Vec<String> {
        let mut kinds: Vec<String> = Vec::new();
        let mut at = 8;
        while at + 8 <= bytes.len() {
            let length = u32::from_be_bytes(bytes[at..at + 4].try_into().expect("4"));
            let kind = String::from_utf8_lossy(&bytes[at + 4..at + 8]).into_owned();
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
            at += 12 + usize::try_from(length).expect("fits");
        }
        kinds
    }

    /// An unlisted name, a path with a folder and an empty name are never found.
    #[test]
    fn an_unlisted_name_is_not_found() {
        for name in [
            "",
            "site.js",
            "../site.css",
            "static/site.css",
            "SITE.CSS",
            "fonts/",
            "fonts/../site.css",
            "gelasio-latin-400-normal.woff2",
        ] {
            assert!(find(name).is_none(), "{name}");
        }
    }
}
