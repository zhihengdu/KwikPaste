//! 隔离进程的缩略图对照探针，只处理显式传入的合成文件，不访问剪贴板或历史库。
use std::{path::Path, time::Instant};

use anyhow::{ensure, Context, Result};
use image::ImageFormat;

/// 生成合成夹具，或在独立进程里测量旧 Rust 路径与系统降采样路径。
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    ensure!(
        std::env::var("KWIKPASTE_SELFTEST").as_deref() == Ok("1")
            && args.first().map(String::as_str) == Some("--selftest-image-decode"),
        "requires KWIKPASTE_SELFTEST=1 and --selftest-image-decode"
    );
    let mode = args.get(1).context("missing generate/rust/native")?;
    let path = Path::new(args.get(2).context("missing synthetic file/directory")?);
    if mode == "generate" {
        return generate(path);
    }
    ensure!(mode == "rust" || mode == "native", "unknown backend");
    let start = Instant::now();
    let mut backend = "rust";
    let native = if mode == "native" {
        native_thumbnail(path)?
    } else {
        None
    };
    let output = if let Some(pixels) = native {
        backend = "ImageIO";
        pixels
    } else {
        let mut pixels = kwikpaste_core::imaging::open(path)?
            .decode()?
            .resize(640, 480, image::imageops::FilterType::Triangle)
            .into_rgba8();
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        pixels
    };
    ensure!(
        output.width() <= 640 && output.height() <= 480,
        "invalid target"
    );
    println!(
        "{}",
        serde_json::json!({
            "requested": mode, "backend": backend,
            "milliseconds": start.elapsed().as_secs_f64() * 1000.,
            "width": output.width(), "height": output.height(),
            "checksum": blake3::hash(output.as_raw()).to_hex().as_str(),
        })
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn native_thumbnail(path: &Path) -> Result<Option<image::RgbaImage>> {
    kwikpaste_core::imaging::image_io::thumbnail(
        path,
        640,
        480,
        kwikpaste_core::imaging::ResizeMode::Contain,
    )
}

#[cfg(target_os = "windows")]
fn native_thumbnail(_path: &Path) -> Result<Option<image::RgbaImage>> {
    anyhow::bail!("this comparison measures macOS ImageIO; Windows uses the WIC probes")
}

/// 覆盖常见分辨率、长图与半透明；拒绝覆盖既有目录。
fn generate(path: &Path) -> Result<()> {
    std::fs::create_dir(path)?;
    for (width, height) in [
        (1920, 1080),
        (3840, 2160),
        (6000, 4000),
        (8000, 6000),
        (64, 8000),
    ] {
        let pixels = image::RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x % 251) as u8, (y % 251) as u8, ((x + y) % 251) as u8, 255])
        });
        for format in [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP] {
            let extension = format
                .extensions_str()
                .first()
                .context("missing extension")?;
            let file = path.join(format!("{width}x{height}.{extension}"));
            if format == ImageFormat::Jpeg {
                image::codecs::jpeg::JpegEncoder::new(std::fs::File::create(file)?)
                    .encode_image(&pixels)?;
            } else {
                pixels.save_with_format(file, format)?;
            }
        }
    }
    let transparent = image::RgbaImage::from_fn(1920, 1080, |x, y| {
        image::Rgba([255, (y % 251) as u8, 32, (x % 256) as u8])
    });
    transparent.save(path.join("transparent.png"))?;
    std::fs::write(path.join("damaged.png"), b"not a valid PNG")?;
    Ok(())
}
