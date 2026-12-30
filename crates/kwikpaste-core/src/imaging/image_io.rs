//! ImageIO 按显示尺寸降采样，直接输出目标缓冲；原图保持完整。
use std::{ffi::c_void, os::unix::ffi::OsStrExt, path::Path, ptr};

use super::{check_rgba_size, ResizeMode};
use anyhow::{ensure, Result};

type Ref = *const c_void;
#[repr(C)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFURLCreateFromFileSystemRepresentation(
        alloc: Ref,
        path: *const u8,
        len: isize,
        directory: u8,
    ) -> Ref;
    fn CFNumberCreate(alloc: Ref, kind: isize, value: *const i32) -> Ref;
    fn CFNumberGetValue(number: Ref, kind: isize, value: *mut i32) -> u8;
    fn CFNumberGetTypeID() -> usize;
    fn CFGetTypeID(value: Ref) -> usize;
    fn CFDictionaryGetValue(dict: Ref, key: Ref) -> Ref;
    fn CFDictionaryCreate(
        alloc: Ref,
        keys: *const Ref,
        values: *const Ref,
        len: isize,
        key_callbacks: Ref,
        value_callbacks: Ref,
    ) -> Ref;
    fn CFRelease(value: Ref);
    static kCFBooleanTrue: Ref;
    static kCFBooleanFalse: Ref;
}
#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    fn CGImageSourceCreateWithURL(url: Ref, options: Ref) -> Ref;
    fn CGImageSourceCopyPropertiesAtIndex(src: Ref, index: usize, options: Ref) -> Ref;
    fn CGImageSourceCreateThumbnailAtIndex(src: Ref, index: usize, options: Ref) -> Ref;
    static kCGImagePropertyPixelWidth: Ref;
    static kCGImagePropertyPixelHeight: Ref;
    static kCGImagePropertyOrientation: Ref;
    static kCGImageSourceShouldCache: Ref;
    static kCGImageSourceCreateThumbnailFromImageAlways: Ref;
    static kCGImageSourceCreateThumbnailWithTransform: Ref;
    static kCGImageSourceThumbnailMaxPixelSize: Ref;
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: Ref;
    fn CGColorSpaceCreateWithName(name: Ref) -> Ref;
    fn CGBitmapContextCreate(
        data: *mut u8,
        w: usize,
        h: usize,
        bits: usize,
        stride: usize,
        space: Ref,
        flags: u32,
    ) -> Ref;
    fn CGContextDrawImage(ctx: Ref, rect: Rect, image: Ref);
    fn CGContextSetInterpolationQuality(ctx: Ref, quality: i32);
}

/// 仅接收 Create/Copy 返回的 CF 对象。所有退出路径都释放，属性字典借出的值不转移所有权。
struct Owned(Ref);
impl Owned {
    fn new(value: Ref) -> Option<Self> {
        (!value.is_null()).then(|| Self(value))
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

const SINT32: isize = 3;
/// 元数据不可信，类型不对或不能无损转成正整数时拒绝使用。
fn number(properties: &Owned, key: Ref) -> Option<u32> {
    let mut value = 0;
    unsafe {
        let n = CFDictionaryGetValue(properties.0, key);
        if n.is_null()
            || CFGetTypeID(n) != CFNumberGetTypeID()
            || CFNumberGetValue(n, SINT32, &mut value) == 0
            || value <= 0
        {
            return None;
        }
    }
    Some(value as u32)
}

/// 不支持的容器交给带限额的 Rust 解码器；超限则直接报错，不能退回整图解码。
pub fn thumbnail(
    path: &Path,
    w: u32,
    h: u32,
    resize: ResizeMode,
) -> Result<Option<image::RgbaImage>> {
    decode(path, w, h, resize, false)
}

/// 磁盘缓存直接需要 RGBA，避免绕经 GPUI 或再次扫描全部像素。
pub(crate) fn disk_thumbnail(path: &Path, edge: u32) -> Result<Option<image::RgbaImage>> {
    decode(path, edge, edge, ResizeMode::Contain, true)
}

/// 在解码前验证源尺寸与目标预算，按旋转后的长宽比指定目标画布。
fn decode(
    path: &Path,
    w: u32,
    h: u32,
    resize: ResizeMode,
    rgba: bool,
) -> Result<Option<image::RgbaImage>> {
    objc2::rc::autoreleasepool(|_| {
        ensure!(w > 0 && h > 0, "empty target image");
        check_rgba_size(w, h)?;
        // ImageIO 的 WebP 路径在大图实测中分配更多内存，保留受限 Rust 路径。
        if super::open(path)?.format() == Some(image::ImageFormat::WebP) {
            return Ok(None);
        }
        let bytes = path.as_os_str().as_bytes();
        let null = ptr::null();
        // 路径按字节传给 CF，源和属性字典一直活到绘制结束。
        let Some((src, props)) = (unsafe {
            (|| {
                let url = Owned::new(CFURLCreateFromFileSystemRepresentation(
                    null,
                    bytes.as_ptr(),
                    bytes.len() as isize,
                    0,
                ))?;
                let src = Owned::new(CGImageSourceCreateWithURL(url.0, null))?;
                let props = Owned::new(CGImageSourceCopyPropertiesAtIndex(src.0, 0, null))?;
                Some((src, props))
            })()
        }) else {
            return Ok(None);
        };
        let (Some(mut sw), Some(mut sh), orientation) = (unsafe {
            (
                number(&props, kCGImagePropertyPixelWidth),
                number(&props, kCGImagePropertyPixelHeight),
                number(&props, kCGImagePropertyOrientation),
            )
        }) else {
            return Ok(None);
        };
        check_rgba_size(sw, sh)?;
        if rgba && sw.max(sh) <= w {
            return Ok(None);
        }
        if matches!(orientation, Some(5..=8)) {
            std::mem::swap(&mut sw, &mut sh);
        }
        let (width, height) = resize.dimensions(w, h, sw, sh);
        check_rgba_size(width, height)?;
        ensure!(width > 0 && height > 0, "empty image");
        let ratio = (f64::from(width) / f64::from(sw))
            .max(f64::from(height) / f64::from(sh))
            .min(1.);
        let max = (f64::from(sw.max(sh)) * ratio).ceil() as i32;
        let Some(mut pixels) = render(&src, width, height, max) else {
            return Ok(None);
        };
        // Quartz 的 BGRA 是预乘 alpha，GPUI 使用直通 alpha。原地还原，不另分配一帧。
        for pixel in pixels.chunks_exact_mut(4) {
            if rgba {
                pixel.swap(0, 2);
            }
            let alpha = u32::from(pixel[3]);
            if alpha != 255 && alpha != 0 {
                for c in &mut pixel[..3] {
                    *c = ((u32::from(*c) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
        Ok(image::RgbaImage::from_raw(width, height, pixels))
    })
}

/// 所有宽高已按 Core 上限检查。借用的选项值覆盖字典生命周期，位图上下文在返回 Vec 之前释放。
fn render(src: &Owned, width: u32, height: u32, max: i32) -> Option<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    let null = ptr::null();
    unsafe {
        let size = Owned::new(CFNumberCreate(null, SINT32, &max))?;
        let keys = [
            kCGImageSourceShouldCache,
            kCGImageSourceCreateThumbnailFromImageAlways,
            kCGImageSourceCreateThumbnailWithTransform,
            kCGImageSourceThumbnailMaxPixelSize,
        ];
        let values = [kCFBooleanFalse, kCFBooleanTrue, kCFBooleanTrue, size.0];
        let opts = Owned::new(CFDictionaryCreate(
            null,
            keys.as_ptr(),
            values.as_ptr(),
            keys.len() as isize,
            null,
            null,
        ))?;
        let thumb = Owned::new(CGImageSourceCreateThumbnailAtIndex(src.0, 0, opts.0))?;
        let space = Owned::new(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
        let mut pixels = vec![0; w * h * 4];
        // kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst
        let ctx = Owned::new(CGBitmapContextCreate(
            pixels.as_mut_ptr(),
            w,
            h,
            8,
            w * 4,
            space.0,
            0x2000 | 2,
        ))?;
        // kCGInterpolationHigh：画布舍入或 Exact 拉伸时也保留目标像素所需的细节。
        CGContextSetInterpolationQuality(ctx.0, 3);
        CGContextDrawImage(
            ctx.0,
            Rect {
                x: 0.,
                y: 0.,
                width: width.into(),
                height: height.into(),
            },
            thumb.0,
        );
        drop(ctx);
        Some(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageDecoder as _;

    #[test]
    fn webp_keeps_the_memory_bounded_rust_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("synthetic.png");
        image::RgbaImage::from_pixel(64, 32, image::Rgba([12, 34, 56, 128]))
            .save_with_format(&path, image::ImageFormat::WebP)
            .unwrap();
        assert!(thumbnail(&path, 16, 16, ResizeMode::Contain)
            .unwrap()
            .is_none());
    }

    #[test]
    fn native_thumbnail_keeps_alpha_size_and_channel_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("透明.png");
        image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 0, 0, 128]))
            .save(&path)
            .unwrap();
        for (w, h, mode, expected) in [
            (10, 10, ResizeMode::Exact, (10, 10)),
            (7, 7, ResizeMode::Contain, (7, 4)),
            (80, 80, ResizeMode::Contain, (80, 40)),
        ] {
            let output = thumbnail(&path, w, h, mode).unwrap().unwrap();
            assert_eq!(output.dimensions(), expected);
            assert!(output.pixels().all(|p| p.0 == [0, 0, 255, 128]));
        }
        let rgba = decode(&path, 10, 5, ResizeMode::Exact, true)
            .unwrap()
            .unwrap();
        assert!(rgba.pixels().all(|p| p.0 == [255, 0, 0, 128]));
    }

    #[test]
    fn native_thumbnail_matches_all_exif_orientations() {
        let dir = tempfile::tempdir().unwrap();
        let image = image::RgbImage::from_fn(40, 24, |x, y| {
            image::Rgb(match (x < 20, y < 12) {
                (true, true) => [255, 0, 0],
                (false, true) => [0, 255, 0],
                (true, false) => [0, 0, 255],
                (false, false) => [255, 255, 0],
            })
        });
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 100)
            .encode_image(&image)
            .unwrap();
        for orientation in 1_u8..=8 {
            let mut exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
            exif.extend_from_slice(&[orientation, 0, 0, 0, 0, 0, 0, 0]);
            let mut encoded = jpeg[..2].to_vec();
            encoded.extend_from_slice(&[0xff, 0xe1]);
            encoded.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
            encoded.extend_from_slice(&exif);
            encoded.extend_from_slice(&jpeg[2..]);
            let path = dir.path().join(format!("rotate-{orientation}.jpg"));
            std::fs::write(&path, encoded).unwrap();
            let mut decoder = super::super::open(&path).unwrap().into_decoder().unwrap();
            let transform = decoder.orientation().unwrap();
            let mut reference = super::super::decode(decoder).unwrap();
            reference.apply_orientation(transform);
            let output = thumbnail(&path, 40, 40, ResizeMode::Contain)
                .unwrap()
                .unwrap();
            assert_eq!(
                output.dimensions(),
                reference
                    .resize(40, 40, image::imageops::FilterType::Triangle)
                    .to_rgba8()
                    .dimensions()
            );
            let reference = reference
                .resize(40, 40, image::imageops::FilterType::Triangle)
                .to_rgba8();
            for (x, y) in [(3, 3), (output.width() - 4, 3), (3, output.height() - 4)] {
                let actual = output.get_pixel(x, y).0;
                let expected = reference.get_pixel(x, y).0;
                for channel in 0..3 {
                    assert!(
                        actual[2 - channel].abs_diff(expected[channel]) <= 5,
                        "orientation {orientation}: {actual:?} vs {expected:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn native_thumbnail_checks_untrusted_sizes_and_invalid_sources() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("damaged.png");
        std::fs::write(&path, b"not an image").unwrap();
        assert!(thumbnail(&path, 40, 40, ResizeMode::Contain)
            .unwrap()
            .is_none());
        assert!(thumbnail(&path, 0, 40, ResizeMode::Exact).is_err());
        assert!(thumbnail(&path, 16_384, 16_384, ResizeMode::Exact).is_err());
        let png = super::super::tests::png_header(100_000, 100_000);
        std::fs::write(&path, png).unwrap();
        // ImageIO 也可能在暴露属性前直接拒绝该头，此时兼容路径仍必须拒绝整图解码。
        assert!(matches!(
            thumbnail(&path, 40, 40, ResizeMode::Contain),
            Err(_) | Ok(None)
        ));
        assert!(super::super::open(&path).unwrap().decode().is_err());
    }
}
