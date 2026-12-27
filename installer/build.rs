use resvg::{tiny_skia, usvg};
use std::{env, fs, path::PathBuf};

// Rasterize the approved artwork once, at 2×. The installer only needs GDI at runtime.
fn main() {
    let background = "../assets/brand/shortcnt-ocaso.png";
    let logo = "../assets/brand/shortcnt-mono-dark.svg";
    println!("cargo:rerun-if-changed={background}");
    println!("cargo:rerun-if-changed={logo}");
    let mut image = tiny_skia::Pixmap::load_png(background).expect("Ocaso background");
    assert_eq!((image.width(), image.height()), (988, 828));
    let tree = usvg::Tree::from_data(&fs::read(logo).unwrap(), &usvg::Options::default()).unwrap();
    let scale = 444.0 / tree.size().width();
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(272.0, 352.0);
    resvg::render(&tree, transform, &mut image.as_mut());
    for pixel in image.data_mut().as_chunks_mut::<4>().0 {
        pixel.swap(0, 2); // Windows DIBs store blue first.
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("background.bgra"), image.data()).unwrap();
}
