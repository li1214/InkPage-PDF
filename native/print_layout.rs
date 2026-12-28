//! Windows printer sizes are device pixels. Compare physical dimensions to
//! handle both landscape paper and printers with unequal X and Y resolution.
use anyhow::{Result, ensure};

#[derive(Debug)]
pub struct Layout {
    pub rotate: bool,
    pub source: [usize; 2],
    pub target: [i32; 2],
    pub offset: [i32; 2],
}
pub fn layout(page: (f32, f32), device: [i32; 2], dpi: [i32; 2]) -> Result<Layout> {
    ensure!(
        device.iter().all(|d| *d > 0) && dpi.iter().all(|d| *d > 0),
        "无法读取打印机纸张尺寸。"
    );
    let (mut w, mut h) = page;
    ensure!(
        w.is_finite() && h.is_finite() && w > 0. && h > 0.,
        "无效页面尺寸。"
    );
    let xp = device[0] as f32 * 72. / dpi[0] as f32;
    let yp = device[1] as f32 * 72. / dpi[1] as f32;
    let rotate = (xp / h).min(yp / w) > (xp / w).min(yp / h);
    if rotate {
        std::mem::swap(&mut w, &mut h)
    }
    let scale = (xp / w).min(yp / h).min(1.);
    let mapped = |points: f32, axis: usize| -> i32 {
        ((points * scale * dpi[axis] as f32 / 72.).round() as i32).clamp(1, device[axis])
    };
    let target = [mapped(w, 0), mapped(h, 1)];
    let offset = [(device[0] - target[0]) / 2, (device[1] - target[1]) / 2];
    // RGB plus alpha is at most 88 MiB per page. Release each page before
    // rendering the next, even for thousands of pages at a high device DPI.
    let density = (dpi[0].max(dpi[1]).min(300) as f32 * scale / 72.)
        .min(11999. / w.max(h))
        .min((22_900_000. / (w * h)).sqrt());
    let source = [
        (w * density).round().max(1.) as usize,
        (h * density).round().max(1.) as usize,
    ];
    Ok(Layout {
        rotate,
        source,
        target,
        offset,
    })
}

#[test]
fn printer_resolution_and_orientation() -> Result<()> {
    let paper = [2400, 3150];
    let portrait = layout((612., 792.), paper, [300, 300])?;
    assert!(!portrait.rotate);
    let flow = layout((792., 612.), paper, [300, 300])?;
    assert!(flow.rotate);
    assert_eq!(flow.target, portrait.target);
    assert_eq!(flow.offset, portrait.offset);
    let small = layout((72., 144.), [5100, 3300], [600, 300])?;
    assert_eq!(small.target, [600, 600]);
    assert_eq!(small.source, [300, 600]);
    assert_eq!(small.offset, [2250, 1350]);
    let poster = layout((50_000., 45_000.), [28000, 18500], [1200, 1200])?;
    assert!(poster.source[0] * poster.source[1] <= 24_000_000);
    assert!(layout((72., 72.), paper, [0, 300]).is_err());
    Ok(())
}
