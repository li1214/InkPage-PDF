# Third-party notices

InkPage PDF's own source is available under the [MIT license](LICENSE). Bundled components retain their respective terms. The generated application includes the texts in `Contents/Resources/Licenses` on macOS and `Resources/Licenses` on Windows.

## Source adaptations

The original editor drew on [ShizukuIchi/pdf-editor](https://github.com/ShizukuIchi/pdf-editor/tree/3cd52d8405966443a67f2ac38aca6921df5e3bf9), copyright (c) 2020 ShizukuIchi, [MIT](licenses/ShizukuIchi-pdf-editor.txt). The Rust port carries forward the page and overlay interaction model, normalized vector strokes and ordered embedding. See `native/ui/canvas.rs`, `native/model.rs` and `native/pdf/write.rs`.

## Distributed components

- [PDFium](https://pdfium.googlesource.com/pdfium/) is a native shared library built by [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries). The build script verifies the SHA-256 of each pinned [pypdfium2 wheel](https://pypi.org/project/pypdfium2/5.13.0/), extracts the native library and distributes its complete BUILD_LICENSES folder. Python is a build and test tool.
- [Noto Sans SC](https://github.com/google/fonts/tree/main/ofl/notosanssc) is copyright 2014–2021 Adobe, under the [SIL Open Font License 1.1](licenses/NotoSansSC-OFL.txt). The static regular face in `assets` is generated from the variable font. Embedded subsets retain the original font license.
- [egui / eframe](https://github.com/emilk/egui), its bundled fonts and other Rust dependencies are identified by version in `Cargo.lock`. The distribution includes `Rust.txt` with the platform dependency inventory, source links, license identifiers and notices. Some packages refer to the license file in the upstream workspace. Those texts are in [licenses/rust](licenses/rust).
- The app uses macOS system frameworks for Finder, menus, image decoding and printing, and Windows system APIs for printing and integration. The platforms supply these components.
