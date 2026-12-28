use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    let target = env::var("TARGET").unwrap();
    let resources = PathBuf::from(env::var_os("OUT_DIR").unwrap())
        .ancestors()
        .find(|d| d.ends_with("build"))
        .and_then(Path::parent)
        .unwrap()
        .join("Resources");
    fs::create_dir_all(&resources).unwrap();
    println!(
        "cargo:rustc-env=INKPAGE_TEST_RESOURCES={}",
        resources.display()
    );
    let copy = |path: &Path| {
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, resources.join(path.file_name().unwrap())).unwrap_or_else(|e| {
            panic!(
                "{}: {e}. Run python3 scripts/prepare_pdfium.py {target} before building.",
                path.display()
            )
        });
    };
    for name in [
        "NotoSansSC-Regular.ttf",
        "icon-small.png",
        "sample.pdf",
        "sample-preview.png",
    ] {
        copy(&Path::new("assets").join(name))
    }
    let windows = target.ends_with("windows-msvc");
    copy(
        &Path::new("artifacts/pdfium")
            .join(&target)
            .join(if windows {
                "pdfium.dll"
            } else {
                "libpdfium.dylib"
            }),
    );
    if target.ends_with("apple-darwin") {
        println!("cargo:rerun-if-changed=native/platform/mac.m");
        let mut objc = cc::Build::new();
        if env::var_os("CARGO_FEATURE_QA").is_some() {
            objc.define("INKPAGE_QA", None);
        }
        objc.file("native/platform/mac.m")
            .flag("-fobjc-arc")
            .compile("mac");
        for framework in ["Cocoa", "PDFKit", "ImageIO", "CoreGraphics"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    #[cfg(windows)]
    if windows {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set("FileDescription", "InkPage PDF")
            .set("ProductName", "InkPage PDF")
            .set("OriginalFilename", "InkPage PDF.exe")
            .compile()
            .unwrap();
    }
}
