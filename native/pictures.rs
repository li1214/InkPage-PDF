use crate::model::{MIB, uid};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, imageops::FilterType};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::{io::Cursor, path::Path, sync::Arc};

#[derive(Debug)]
pub struct Picture {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
    pub jpeg: bool,
}
pub fn ext(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn supported(path: &Path) -> bool {
    matches!(
        ext(path).as_str(),
        "png" | "jpg" | "jpe" | "jfif" | "jpeg" | "gif" | "bmp" | "webp" | "avif"
    )
}
fn decoder(bytes: &[u8]) -> Result<impl ImageDecoder + '_> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_height = Some(32000);
    limits.max_image_width = Some(32000);
    limits.max_alloc = Some(320 * MIB as u64);
    reader.limits(limits);
    let d = reader
        .into_decoder()
        .context("无法读取图片，请检查文件是否已下载完整。")?;
    let (w, h) = d.dimensions();
    ensure!(
        w > 0
            && h > 0
            && u64::from(w) * u64::from(h) <= 64000000
            && d.total_bytes() <= 320 * MIB as u64,
        "图片像素过多，请缩小后再插入。"
    );
    Ok(d)
}
impl Picture {
    pub fn decode(&self) -> Result<DynamicImage> {
        Ok(DynamicImage::from_decoder(decoder(&self.bytes)?)?)
    }
    fn embedded(bytes: Vec<u8>, jpeg: bool) -> Result<Self> {
        ensure!(bytes.len() <= 36 * MIB, "工程内的图片过大。");
        let format = image::guess_format(&bytes)?;
        ensure!(
            format
                == if jpeg {
                    ImageFormat::Jpeg
                } else {
                    ImageFormat::Png
                },
            "图片格式与文件头不符。"
        );
        let (width, height) = decoder(&bytes)?.dimensions();
        ensure!(width.max(height) <= 3000, "工程图片长边超过 3000 像素。");
        Ok(Self {
            id: uid(),
            width,
            height,
            bytes,
            jpeg,
        })
    }
    pub fn load(path: &Path) -> Result<Arc<Self>> {
        let bytes = crate::files::read_bounded(path, 24 * MIB)?;
        let jpeg = matches!(image::guess_format(&bytes), Ok(ImageFormat::Jpeg));
        let mut img = if ext(path) == "avif" {
            crate::platform::avif(&bytes)?
        } else {
            let mut d = decoder(&bytes)?;
            let orientation = d
                .orientation()
                .unwrap_or(image::metadata::Orientation::NoTransforms);
            let mut img =
                DynamicImage::from_decoder(d).context("无法读取图片，请检查图片内容。")?;
            img.apply_orientation(orientation);
            img
        };
        if img.width().max(img.height()) > 3000 {
            img = img.resize(3000, 3000, FilterType::Triangle)
        }
        let mut output = Vec::new();
        if jpeg {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, 95)
                .encode_image(&img)?;
        } else {
            img.into_rgba8()
                .write_to(&mut Cursor::new(&mut output), ImageFormat::Png)?;
        }
        Ok(Arc::new(Self::embedded(output, jpeg)?))
    }
}
pub fn load_batch(paths: &[std::path::PathBuf]) -> Result<Vec<Arc<Picture>>> {
    ensure!(
        !paths.is_empty() && paths.len() <= 100,
        "一次可插入 1 到 100 张图片。"
    );
    let (mut size, mut output) = (0, 0);
    let mut all = vec![];
    for path in paths {
        if !supported(path) {
            bail!("暂不支持该图片格式，请使用 PNG、JPEG、WebP、GIF、BMP 或 AVIF。")
        }
        let n = path.metadata()?.len();
        ensure!(n <= 24 * MIB as u64, "单张图片不能超过 24 MiB。");
        size += n;
        ensure!(
            size <= 128 * MIB as u64,
            "每次插入图片合计不能超过 128 MiB。"
        );
        let image = Picture::load(path)?;
        output += image.bytes.len();
        ensure!(output <= 96 * MIB, "图片总量过大，请分批处理。");
        all.push(image)
    }
    Ok(all)
}
impl Serialize for Picture {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut text = String::from(if self.jpeg {
            "data:image/jpeg;base64,"
        } else {
            "data:image/png;base64,"
        });
        STANDARD.encode_string(&self.bytes, &mut text);
        s.serialize_str(&text)
    }
}
impl<'de> Deserialize<'de> for Picture {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let data = String::deserialize(d)?;
        if data.len() >= 48 * MIB {
            return Err(D::Error::custom("工程图片超过限制"));
        }
        let (raw, jpeg) = if let Some(raw) = data.strip_prefix("data:image/jpeg;base64,") {
            (raw, true)
        } else if let Some(raw) = data.strip_prefix("data:image/png;base64,") {
            (raw, false)
        } else {
            return Err(D::Error::custom("未知图片格式"));
        };
        Self::embedded(STANDARD.decode(raw).map_err(D::Error::custom)?, jpeg)
            .map_err(D::Error::custom)
    }
}
