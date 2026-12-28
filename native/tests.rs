use super::{files, model::*, pdf::*, pictures::*};
use anyhow::Result;
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
static LIBRARY: Mutex<()> = Mutex::new(());
fn sample(e: &mut Engine) -> Result<Book> {
    e.open_paths(&[crate::resources()?.join("sample.pdf")])
}
#[test]
fn engine_roundtrip() -> Result<()> {
    let _guard = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
    let mut engine = Engine::new()?;
    let mut book = sample(&mut engine)?;
    assert_eq!(book.pages.len(), 3);
    assert!(!book.restricted());
    let orig = book.sources[0].clone();
    assert!(Arc::ptr_eq(&engine.export(&book, false)?, &orig.data));
    let page = Arc::make_mut(&mut book.pages[0]);
    let t = engine.text(&orig, page)?;
    let runs = group_runs(&t.runs, &[], true);
    let r = runs.iter().find(|r| r.indexes.contains(&12)).unwrap();
    println!("run {r:?}");
    assert!(!r.text.is_empty());
    assert!(!t.search(&fold(&r.text)).is_empty());
    let first = engine.render(&orig, page, 596, 842)?;
    page.removed = r.indexes.clone();
    let blank = engine.render(&orig, page, 596, 842)?;
    assert!(first != blank);
    let mut mark = Mark::new(Kind::Text, r.turn, r.rect, r.color);
    mark.size = r.size;
    mark.text = "山川生活馆".into();
    mark.replaces = Some(12);
    page.marks.push(mark);
    let bytes = files::project(&book)?;
    let fresh = engine.load_project(&bytes)?;
    assert_eq!(files::project(&fresh)?, bytes);
    let edited = engine.export(&fresh, false)?;
    let after = engine.inspect("test.pdf".into(), edited, None)?;
    let result = engine.text(&after, &Page::new(0, 0, after.geometry[0]))?;
    println!(
        "output {:?}",
        result
            .glyphs
            .iter()
            .map(|g| g.ch)
            .collect::<String>()
            .chars()
            .take(150)
            .collect::<String>()
    );
    assert!(!result.search("山川生活馆").is_empty());
    assert!(result.search(&fold(&r.text)).is_empty());
    let mut restored = fresh.pages[0].as_ref().clone();
    restored.removed.clear();
    assert!(engine.render(&orig, &restored, 596, 842)? == first);
    Ok(())
}
#[test]
fn previous_projects() -> Result<()> {
    let Some(base) = std::env::var_os("INKPAGE_LEGACY_FIXTURES") else {
        return Ok(());
    };
    let root = Path::new(&base);
    let dest = root.join("native");
    std::fs::create_dir_all(&dest)?;
    let _guard = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
    let mut e = Engine::new()?;
    for stem in [
        "installed-013/报价修订",
        "installed-013/拖入图片",
        "独立排版",
        "retina-012/拖放缩放工程",
    ] {
        let b = e.open_paths(&[root.join(format!("{stem}.inkpage"))])?;
        println!("Read {stem} + {} pages", b.pages.len());
        let name = Path::new(stem).file_name().unwrap().to_string_lossy();
        let now = std::time::Instant::now();
        let pdf = e.export(&b, false)?;
        println!("Exported {} bytes in {:?}", pdf.len(), now.elapsed());
        std::fs::write(dest.join(format!("{name}.pdf")), pdf)?;
        std::fs::write(dest.join(format!("{name}.inkpage")), files::project(&b)?)?;
    }
    for name in ["只读样本", "彩色底纹", "坏文件"] {
        let result = e.open_paths(&[root.join("installed-013").join(format!("{name}.pdf"))]);
        if name == "坏文件" {
            assert!(result.is_err());
            continue;
        }
        let b = result?;
        if name == "只读样本" {
            assert!(b.signed());
            assert!(e.export(&b, false).is_err());
            assert!(e.export(&b, true).is_ok())
        }
    }
    let mut apple = e.open_paths(&[root.join("apple/系统排版.pdf")])?;
    let p = Arc::make_mut(&mut apple.pages[0]);
    let data = e.text(&apple.sources[0], p)?;
    let groups = group_runs(&data.runs, &[], true);
    println!(
        "Apple {:?}",
        groups.iter().map(|g| &g.text).collect::<Vec<_>>()
    );
    let r = groups.into_iter().find(|r| r.text == "松岚工作室").unwrap();
    p.removed = r.indexes;
    let mut m = Mark::new(Kind::Text, r.turn, r.rect, r.color);
    m.size = r.size;
    m.text = "沐光工作室".into();
    p.marks.push(m);
    std::fs::write(dest.join("苹果改字.pdf"), e.export(&apple, false)?)?;
    let paths = ["照片.jpg", "透明 图片.PNG"].map(|p| root.join("installed-013").join(p));
    let imgs = load_batch(&paths)?;
    for img in &imgs {
        assert!(img.decode().is_ok())
    }
    Ok(())
}

#[test]
fn safe_export_and_aliases() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let original = dir.path().join("原始合同.PDF");
    let link = dir.path().join("同一合同.pdf");
    let target = dir.path().join("校对.pdf");
    let pdf = b"%PDF-1.7\n%%EOF";
    std::fs::write(&original, b"untouched")?;
    std::fs::hard_link(&original, &link)?;
    let sources = [original.clone()];
    for path in [&original, &link] {
        assert!(files::write_output(path, pdf, false, &sources).is_err());
        assert_eq!(std::fs::read(path)?, b"untouched")
    }
    #[cfg(unix)]
    {
        let symbolic = dir.path().join("链接.pdf");
        std::os::unix::fs::symlink(&original, &symbolic)?;
        assert!(files::write_output(&symbolic, pdf, false, &sources).is_err());
        assert!(symbolic.is_symlink());
    }
    assert!(files::write_output(&target, pdf, true, &sources).is_err());
    assert!(files::write_output(&target, b"bad data", false, &sources).is_err());
    assert!(!target.exists());
    files::write_output(&target, pdf, false, &sources)?;
    assert!(files::read_bounded(&target, pdf.len() - 1).is_err());
    assert_eq!(files::read_bounded(&target, pdf.len())?, pdf);
    assert_eq!(files::display_name("COM1.pdf"), "_COM1");
    assert_eq!(files::display_name("询价/第1版.pdf"), "询价_第1版");
    Ok(())
}
#[test]
fn history_shares_unedited_pages_and_limits_depth() -> Result<()> {
    let mut b = Book::blank();
    b.append(&Book::blank())?;
    let mut h = History::new(b, false);
    let base = h.now.book.clone();
    assert!(!h.dirty());
    h.mutate(|p| p.turn = 90);
    assert!(!Arc::ptr_eq(&base.pages[0], &h.now.book.pages[0]));
    assert!(Arc::ptr_eq(&base.pages[1], &h.now.book.pages[1]));
    assert!(h.dirty());
    h.saved();
    h.undo();
    assert!(h.dirty() && h.can_redo());
    h.redo();
    assert!(!h.dirty());
    h.undo();
    for _ in 0..88 {
        h.mutate(|p| p.turn = (p.turn + 90) % 360)
    }
    assert!(!h.can_redo());
    let mut depth = 0;
    while h.can_undo() {
        h.undo();
        depth += 1
    }
    assert_eq!(depth, 80);
    Ok(())
}
#[test]
fn rotated_cropbox_placement_is_reversible() {
    let g = Geometry {
        left: 51.,
        bottom: 37.,
        width: 600.,
        height: 800.,
        turn: 90,
    };
    let a = pt(73., 109.);
    let b = Rect::new(10., 20., 250., 170.);
    let pdf = g.to_pdf(a, 0);
    assert_eq!((pdf.x, pdf.y), (124., 728.));
    for t in [0, 90, 180, 270] {
        let p = g.transform(a, 0, t);
        assert_eq!(g.to_pdf(p, t).dist(pdf), 0.);
        let q = g.transform_rect(b, 0, t);
        let back = g.transform_rect(q, t, 0);
        assert_eq!(back.start().dist(b.start()) + back.end().dist(b.end()), 0.);
        let mut m = Mark::new(Kind::Rectangle, t, q, PALETTE[0]);
        m.move_by(g, 1e6, 1e6);
        let corner = m.rect.end();
        assert_eq!((corner.x, corner.y), g.size(t));
        m.center_at(g, pt(-10., -20.));
        assert_eq!((m.rect.x, m.rect.y), (0., 0.));
    }
}
#[test]
fn extract_preserves_explicit_order_and_validates_ranges() -> Result<()> {
    assert_eq!(range("3，1—2,2,5-6", 6)?, [2, 0, 1, 4, 5]);
    for input in ["", "0", "2-1", "2-3-4", "6-7", "1,,2", "-1", "2-"] {
        assert!(range(input, 6).is_err());
    }
    let mut book = Book::blank();
    book.append(&Book::blank())?;
    assert_ne!(book.pages[0].id, book.pages[1].id);
    assert_eq!(book.extract(&[1, 0])?.pages[0].id, book.pages[1].id);
    assert!(book.extract(&[2]).is_err());
    assert!(book.extract(&[]).is_err());
    let first = book.pages[0].clone();
    book.pages.resize(MAX_PAGES, first);
    assert!(book.append(&Book::blank()).is_err());
    assert_eq!(book.pages.len(), MAX_PAGES);
    Ok(())
}
#[test]
fn blank_project_validation_and_print_equivalence() -> Result<()> {
    let _guard = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
    let mut e = Engine::new()?;
    let mut book = Book::blank();
    let mut m = Mark::new(Kind::Text, 0, Rect::new(30., 50., 205., 24.), PALETTE[1]);
    m.text = "中文校对 123".into();
    m.size = 16.;
    Arc::make_mut(&mut book.pages[0]).marks.push(m);
    let raw = files::project(&book)?;
    let b = e.load_project(&raw)?;
    let print = e.export(&b, true)?;
    let print_doc = e.print_document(print.clone())?;
    assert_eq!(print_doc.count(), 1);
    assert!(print_doc.print_size(0)?.0 > 500.);
    assert!(print_doc.print_size(1).is_err());
    for (turn, w, h) in [(false, 512, 720), (true, 720, 512)] {
        let pixels = print_doc.print_pixels(0, turn, w, h)?;
        assert_eq!(pixels.len(), 4 * w * h);
        assert!(pixels.iter().any(|&byte| byte < 200));
    }
    assert!(print_doc.print_pixels(0, false, 24000, 24000).is_err());
    let source = e.inspect("print.pdf".into(), print, None)?;
    let p = Page::new(0, 0, source.geometry[0]);
    let txt = e.text(&source, &p)?;
    assert!(!txt.search("中文校对").is_empty());
    let export = e.export(&b, false)?;
    let exported = e.inspect("export.pdf".into(), export, None)?;
    assert!(e.render(&source, &p, 512, 720)? == e.render(&exported, &p, 512, 720)?);
    let json: serde_json::Value = serde_json::from_slice(&raw)?;
    for (key, val) in [
        ("/version", serde_json::json!(99)),
        ("/pages", serde_json::json!([])),
        ("/pages/0/src", serde_json::json!(0)),
        ("/pages/0/turn", serde_json::json!(45)),
        ("/pages/0/marks/0/size", serde_json::json!(0)),
        ("/pages/0/marks/0/text", serde_json::json!("")),
        ("/pages/0/removed", serde_json::json!([1])),
    ] {
        let mut bad = json.clone();
        *bad.pointer_mut(key).unwrap() = val;
        assert!(
            e.load_project(&serde_json::to_vec(&bad)?).is_err(),
            "accepted {key}"
        );
    }
    assert!(e.load_project(b"not a project").is_err());
    assert!(
        e.inspect("bad.pdf".into(), Arc::from(&b"bad"[..]), None)
            .is_err()
    );
    Ok(())
}

#[test]
fn chinese_font_contains_visible_shapes_and_rejects_missing_characters() -> Result<()> {
    let _guard = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
    let mut engine = Engine::new()?;
    let mut b = Book::blank();
    let mut mark = Mark::new(Kind::Text, 0, Rect::new(20., 20., 510., 25.), [0, 0, 0]);
    mark.text = "青屿设计服务报价单示例文档中文编辑器兰州金额签名".to_string();
    mark.size = 20.;
    Arc::make_mut(&mut b.pages[0]).marks.push(mark.clone());
    let bytes = engine.export(&b, false)?;
    let pdf = engine.print_document(bytes)?;
    let pixels = pdf.print_pixels(0, false, 1191, 1684)?;
    for (i, c) in mark.text.chars().enumerate() {
        let mut ink = 0;
        for y in 40..94 {
            for x in 40 + i * 40..80 + i * 40 {
                if pixels[(y * 1191 + x) * 4] < 160 {
                    ink += 1
                }
            }
        }
        assert!(ink > 90, "missing ink for {c} at index {i} ({ink})");
    }
    Arc::make_mut(&mut b.pages[0]).marks[0].text = "\u{10ffff}".to_string();
    assert!(engine.export(&b, false).is_err());
    assert!(engine.export(&b, true).is_err());
    Ok(())
}

#[test]
fn signature_prints_only_unchanged_original_and_duplicates_are_independent() -> Result<()> {
    let _guard = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
    let mut e = Engine::new()?;
    let mut b = sample(&mut e)?;
    let original = b.sources[0].data.clone();
    let mut new = original.to_vec();
    new.extend_from_slice(b"\n% /Perms\n");
    let signed = e.inspect("protected.pdf".into(), new.into(), None)?;
    let mut locked = Book::single(signed.clone());
    assert!(locked.signed());
    assert!(Arc::ptr_eq(&signed.data, &e.export(&locked, true)?));
    assert!(e.export(&locked, false).is_err());
    assert!(locked.append(&b).is_err());
    assert!(locked.extract(&[0]).is_err());
    Arc::make_mut(&mut locked.pages[0]).turn = 90;
    assert!(e.export(&locked, true).is_err());
    let duplicate = b.pages[0].duplicate();
    b.pages.insert(1, Arc::new(duplicate));
    Arc::make_mut(&mut b.pages[0]).removed.push(12);
    let result = e.export(&b, false)?;
    let after = e.inspect("duplicates.pdf".into(), result, None)?;
    assert_eq!(after.geometry.len(), 4);
    for n in 0..=1 {
        let p = Page::new(0, n, after.geometry[n]);
        assert_eq!(e.search(&after, &p, "栖岸生活馆")?.len(), n)
    }
    Ok(())
}
