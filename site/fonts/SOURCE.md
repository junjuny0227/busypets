# Font source

`Galmuri11.woff2` is Galmuri11 Regular **v2.40.4**. It comes from the same release as the app's bitmap font (`assets/fonts/Galmuri11.bdf`, see `assets/fonts/SOURCE.md`) and is copied unchanged from the zip.

- Repository: https://github.com/quiple/galmuri (by Lee Minseo, quiple)
- Downloaded from: https://github.com/quiple/galmuri/releases/download/v2.40.4/Galmuri-v2.40.4.zip (2026-12-17)
- zip SHA-256: `c8b3d9861a62ae73c8b1178091401cd79994812437ef386413f6dd54856e60e7` (the same zip as `assets/fonts/SOURCE.md`)
- `Galmuri11.woff2` SHA-256: `8bad9322b3340bfb5cb26cb00f4752bf4c8e7d1b526bb07205f4af458eebed31`
- License: SIL Open Font License 1.1. The license text is `assets/fonts/OFL.txt` (the release's `LICENSE.txt`, byte for byte). The site build publishes it as `fonts/OFL.txt` next to the fonts.

The build (`site/vite-plugins/busypets-assets.ts`) subsets this file per page language to the characters that page uses, so each page loads a small `fonts/galmuri11-<locale>.woff2`. The subsets stay under the OFL; the font name is unchanged because the OFL notice declares no Reserved Font Name.
