use anyhow::{Context, Result, ensure};
use avif_decode::{Decoder, Image};
use image::{DynamicImage, ImageBuffer};

// Windows may have no Store codec installed. Check both AV1 planes before
// allocating any decoded frame, then decode locally with rav1d.
pub fn avif(bytes: &[u8]) -> Result<DynamicImage> {
    {
        let file = avif_parse::read_avif(&mut &bytes[..])?;
        for frame in [
            Some(file.primary_item_metadata()?),
            file.alpha_item_metadata()?,
        ]
        .into_iter()
        .flatten()
        {
            let (w, h) = (frame.max_frame_width.get(), frame.max_frame_height.get());
            ensure!(
                w <= 32000 && h <= 32000 && u64::from(w) * u64::from(h) <= 64_000_000,
                "图片像素过多，请缩小后再插入。"
            )
        }
    }
    macro_rules! plane {
        ($img:expr,$constructor:ident) => {{
            let (data, width, height) = $img.into_contiguous_buf();
            DynamicImage::$constructor(
                ImageBuffer::from_raw(
                    width.try_into()?,
                    height.try_into()?,
                    bytemuck::cast_slice(&data).to_vec(),
                )
                .context("无法读取 AVIF 图片通道。")?,
            )
        }};
    }
    Ok(match Decoder::from_avif(bytes)?.to_image()? {
        Image::Rgb8(i) => plane!(i, ImageRgb8),
        Image::Rgba8(i) => plane!(i, ImageRgba8),
        Image::Rgb16(i) => plane!(i, ImageRgb16),
        Image::Rgba16(i) => plane!(i, ImageRgba16),
        Image::Gray8(i) => plane!(i, ImageLuma8),
        Image::Gray16(i) => plane!(i, ImageLuma16),
    })
}
