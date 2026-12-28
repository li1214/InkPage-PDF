//! Native file access, v1 project interchange, atomic replacement and recents.
use crate::{model::*, pdf::Engine, pictures::ext};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tempfile::NamedTempFile;

pub fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let f = File::open(path)
        .with_context(|| format!("无法打开「{}」，请检查文件是否存在及读取权限。", name(path)))?;
    let info = f.metadata()?;
    ensure!(info.is_file() && info.len() > 0, "请打开非空的普通文件。");
    ensure!(
        info.len() <= limit as u64,
        "「{}」超过大小限制。",
        name(path)
    );
    let mut data = Vec::with_capacity(info.len() as usize);
    f.take(limit as u64 + 1).read_to_end(&mut data)?;
    ensure!(data.len() <= limit, "文件在读取过程中超过了限制。");
    Ok(data)
}
pub fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
pub fn display_name(name: &str) -> String {
    let clean = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
    let base = Path::new(&clean)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("未命名文档");
    let s = base
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect::<String>();
    let s = s.trim_matches([' ', '.']);
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    if s.is_empty() {
        "未命名文档".into()
    } else if matches!(&*stem, "CON" | "PRN" | "AUX" | "NUL")
        || (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
    {
        format!("_{s}")
    } else {
        s.to_string()
    }
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("目标文件夹无效。")?;
    let mut tmp = NamedTempFile::new_in(dir).context("无法创建文件，请检查文件夹权限。")?;
    tmp.write_all(bytes).context("写入失败，请检查磁盘空间。")?;
    tmp.as_file_mut().sync_all()?;
    tmp.persist(path)
        .map_err(|e| e.error)
        .context("无法写入目标文件，请检查权限或换一个文件名。")?;
    Ok(())
}
pub fn write_output(path: &Path, bytes: &[u8], project: bool, originals: &[PathBuf]) -> Result<()> {
    ensure!(
        !bytes.is_empty() && bytes.len() <= MAX_PROJECT,
        "生成的数据为空或超过 256 MiB。"
    );
    if project {
        ensure!(
            ext(path) == "inkpage" && bytes.starts_with(br#"{"format":"inkpage-project""#),
            "请使用 .inkpage 扩展名。"
        )
    } else {
        ensure!(
            ext(path) == "pdf"
                && memchr::memmem::find(&bytes[..1024.min(bytes.len())], b"%PDF-").is_some(),
            "请使用 .pdf 扩展名。"
        )
    }
    ensure!(!path.is_symlink(), "请选择真实文件路径，避免覆盖链接。");
    for original in originals {
        if path == original
            || (path.exists() && original.exists() && same_file::is_same_file(original, path)?)
        {
            bail!("为保护当前打开的原件，请使用新文件名导出。")
        }
    }
    atomic_write(path, bytes)
}

#[derive(Deserialize)]
struct StoredSource<'a> {
    name: String,
    #[serde(borrow)]
    base64: &'a str,
}
#[derive(Deserialize)]
struct Project<'a> {
    format: String,
    version: u32,
    name: String,
    #[serde(borrow)]
    sources: Vec<StoredSource<'a>>,
    pages: Vec<Arc<Page>>,
}
#[derive(Serialize)]
struct Output<'a> {
    format: &'static str,
    version: u32,
    name: &'a str,
    sources: Vec<Encoded<'a>>,
    pages: &'a [Arc<Page>],
}
#[derive(Serialize)]
struct Encoded<'a> {
    name: &'a str,
    #[serde(serialize_with = "encode")]
    base64: &'a [u8],
}
fn encode<S: serde::Serializer>(data: &&[u8], s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&STANDARD.encode(data))
}
struct Limited(Vec<u8>);
impl Write for Limited {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.0.len() + buf.len() > MAX_PROJECT {
            return Err(std::io::Error::other(
                "工程超过 256 MiB，请减少图片或拆分文档。",
            ));
        }
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub fn project(book: &Book) -> Result<Vec<u8>> {
    ensure!(!book.signed(), "数字签名文档仅供阅读和打印。");
    book.size_check()?;
    let output = Output {
        format: "inkpage-project",
        version: 1,
        name: &book.name,
        sources: book
            .sources
            .iter()
            .map(|s| Encoded {
                name: &s.name,
                base64: &s.data,
            })
            .collect(),
        pages: &book.pages,
    };
    let mut bytes = Limited(vec![]);
    serde_json::to_writer(&mut bytes, &output)
        .context("工程保存失败，请检查图片数量和文件大小。")?;
    Ok(bytes.0)
}
impl Engine {
    pub fn load_project(&mut self, bytes: &[u8]) -> Result<Book> {
        const BAD: &str = "工程文件不完整或版本不兼容，请检查原文件。";
        ensure!(bytes.len() <= MAX_PROJECT, BAD);
        let saved: Project = serde_json::from_slice(bytes).context(BAD)?;
        ensure!(
            saved.format == "inkpage-project"
                && saved.version == 1
                && saved.name.chars().count() <= 512
                && saved.sources.len() <= MAX_PAGES
                && (1..=MAX_PAGES).contains(&saved.pages.len()),
            BAD
        );
        let mut total = 0;
        let mut sources = vec![];
        for s in saved.sources {
            ensure!(
                s.name.chars().count() <= 512
                    && s.base64.len() <= (MAX_DOC - total).div_ceil(3) * 4,
                BAD
            );
            let data = STANDARD.decode(s.base64).context(BAD)?;
            total += data.len();
            ensure!(total <= MAX_DOC, BAD);
            sources.push(self.inspect(s.name, data.into(), None)?)
        }
        let mut book = Book {
            name: saved.name,
            sources,
            pages: saved.pages,
        };
        for p in &mut book.pages {
            let p = Arc::make_mut(p);
            ensure!(
                p.src >= -1
                    && valid_turn(p.turn)
                    && p.marks.len() <= 20000
                    && p.marks.iter().all(Mark::valid)
                    && p.removed.len() <= 1_000_000
                    && p.removed.iter().all(|i| *i < 10_000_000),
                BAD
            );
            if p.src == -1 {
                ensure!(p.removed.is_empty() && p.index == 0, BAD)
            } else {
                p.geom = *book
                    .sources
                    .get(p.src as usize)
                    .and_then(|s| s.geometry.get(p.index))
                    .context(BAD)?
            }
            p.removed.sort_unstable();
            p.removed.dedup();
        }
        book.size_check()?;
        ensure!(
            !book.signed() || book.unchanged(),
            "包含数字签名的工程不能应用编辑，请打开原件。"
        );
        ensure!(
            !book.restricted() || book.pristine_order(),
            "交互式表单不支持合并或排序。"
        );
        Ok(book)
    }
    pub fn open_paths(&mut self, paths: &[PathBuf]) -> Result<Book> {
        ensure!(
            (1..=100).contains(&paths.len()),
            "一次可打开 1 到 100 个文件。"
        );
        if paths.len() == 1 && ext(&paths[0]) == "inkpage" {
            return self.load_project(&read_bounded(&paths[0], MAX_PROJECT)?);
        }
        let mut total = 0;
        let mut result: Option<Book> = None;
        for path in paths {
            ensure!(
                ext(path) == "pdf",
                "工程请单独打开，图片请拖入已打开的 PDF 页面。"
            );
            let data = read_bounded(path, MAX_DOC - total)?;
            total += data.len();
            let book = Book::single(self.inspect(name(path), data.into(), Some(path.clone()))?);
            if let Some(previous) = &mut result {
                previous.append(&book)?
            } else {
                result = Some(book)
            }
        }
        result.context("未选择文件。")
    }
}

#[derive(Clone, Deserialize, Serialize, Debug)]
pub struct Recent {
    pub path: PathBuf,
    pub name: String,
    pub modified: u64,
    #[serde(default)]
    pub id: String,
}
pub struct Recents {
    pub entries: Vec<Recent>,
    file: PathBuf,
}
impl Recents {
    pub fn load(dir: PathBuf) -> Self {
        let file = dir.join("recent-files.json");
        let mut entries: Vec<Recent> = read_bounded(&file, MIB)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        entries
            .retain(|e| matches!(ext(&e.path).as_str(), "pdf" | "inkpage") && e.path.is_absolute());
        entries.truncate(10);
        Self { entries, file }
    }
    pub fn remember(&mut self, paths: &[PathBuf]) {
        for path in paths.iter().rev() {
            self.entries.retain(|r| r.path != *path);
            let modified = std::time::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_millis() as u64;
            self.entries.insert(
                0,
                Recent {
                    name: name(path),
                    path: path.clone(),
                    modified,
                    id: format!("{modified}-{}", uid()),
                },
            );
            self.entries.truncate(10);
        }
        let _ = self.save();
    }
    pub fn clear(&mut self) -> Result<()> {
        self.entries.clear();
        self.save()
    }
    fn save(&self) -> Result<()> {
        fs::create_dir_all(self.file.parent().context("无效的设置目录。")?)?;
        atomic_write(&self.file, &serde_json::to_vec(&self.entries)?)
    }
}
