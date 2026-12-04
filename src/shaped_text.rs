//! egui 0.31 does not shape complex scripts. Shape Myanmar UI labels with
//! Windows complex-script text APIs and cache their DPI-aware raster.
use eframe::egui;
use std::collections::VecDeque;
#[cfg(not(windows))]
use std::sync::{Arc, OnceLock};

pub fn needs_shaping(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c as u32,0x1000..=0x109f|0xa9e0..=0xa9ff|0xaa60..=0xaa7f))
}
#[cfg(not(windows))]
fn fontdb() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            #[cfg(windows)]
            {
                let dir = std::env::var_os("WINDIR")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| r"C:\Windows".into())
                    .join("Fonts");
                for name in ["mmrtext.ttf", "segoeui.ttf"] {
                    if let Ok(bytes) = std::fs::read(dir.join(name)) {
                        db.load_font_data(bytes);
                    }
                }
            }
            #[cfg(not(windows))]
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone()
}
#[cfg(not(windows))]
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
#[cfg(not(windows))]
fn runs(text: &str) -> Vec<(bool, String)> {
    let mut runs: Vec<(bool, String)> = vec![];
    for c in text.chars() {
        let myanmar = if c.is_whitespace() || matches!(c, '\u{200c}' | '\u{200d}') {
            runs.last().is_some_and(|r| r.0)
        } else {
            needs_shaping(&c.to_string())
        };
        if let Some(last) = runs.last_mut().filter(|r| r.0 == myanmar) {
            last.1.push(c);
        } else {
            runs.push((myanmar, c.to_string()));
        }
    }
    runs
}
#[cfg(not(windows))]
fn tree(text: &str, size: f32) -> Option<usvg::Tree> {
    let width = (text.chars().count() as f32 * size * 2. + size * 4.).clamp(64., 16000.);
    let fonts = fontdb();
    #[cfg(windows)]
    if !fonts
        .faces()
        .any(|face| face.families.iter().any(|(name, _)| name == "Myanmar Text"))
    {
        return None;
    }
    let options = usvg::Options {
        fontdb: fonts,
        ..Default::default()
    };
    let wrap = |content: &str| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{}">{content}</svg>"#,
            size * 5.
        )
    };
    let mut content = String::new();
    let mut x = size;
    // Independent text nodes are necessary: tspan/font changes alone still
    // let usvg shape a mixed-script chunk using its leading Latin script.
    fn advance(group: &usvg::Group) -> Option<f32> {
        for node in group.children() {
            match node {
                usvg::Node::Text(text) => return Some(text.bounding_box().width()),
                usvg::Node::Group(group) => {
                    if let Some(width) = advance(group) {
                        return Some(width);
                    }
                }
                _ => {}
            }
        }
        None
    }
    for (myanmar, run) in runs(text) {
        let node = |x: f32| {
            format!(
                r#"<text x="{x}" y="{}" font-family="{}" font-size="{size}" fill="white" xml:space="preserve" xml:lang="my">{}</text>"#,
                size * 3.,
                if myanmar { "Myanmar Text" } else { "Segoe UI" },
                escaped(&run)
            )
        };
        let part = usvg::Tree::from_str(&wrap(&node(0.)), &options).ok()?;
        content.push_str(&node(x));
        x += advance(part.root()).unwrap_or(run.chars().count() as f32 * size / 3.);
    }
    let svg = wrap(&content);
    usvg::Tree::from_str(&svg, &options).ok()
}
#[cfg(not(windows))]
fn render(text: &str, size: f32, scale: f32) -> Option<egui::ColorImage> {
    let tree = tree(text, size)?;
    let b = tree.root().abs_bounding_box();
    let w = ((b.width() + 4.) * scale).ceil() as u32;
    let h = ((b.height() + 4.) * scale).ceil() as u32;
    if w == 0 || h == 0 || w > 16384 || u64::from(w) * u64::from(h) > 2_000_000 {
        return None;
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    let transform = resvg::tiny_skia::Transform::from_row(
        scale,
        0.,
        0.,
        scale,
        (2. - b.x()) * scale,
        (2. - b.y()) * scale,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    if !pixmap.data().chunks_exact(4).any(|p| p[3] > 0) {
        return None;
    }
    Some(egui::ColorImage::from_rgba_premultiplied(
        [w as usize, h as usize],
        pixmap.data(),
    ))
}
// DrawTextW uses Windows complex-script shaping (including Myanmar glyph
// reordering and mark positioning). Rasterize a grayscale coverage mask rather
// than ClearType RGB fringes; egui supplies the foreground tint.
#[cfg(windows)]
fn render(text: &str, size: f32, scale: f32) -> Option<egui::ColorImage> {
    use std::ptr::null_mut;
    use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let family: Vec<u16> = "Myanmar Text\0".encode_utf16().collect();
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let font = CreateFontW(
            -(size * scale).round() as i32,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            family.as_ptr(),
        );
        if font.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old_font = SelectObject(dc, font);
        let flags = DT_SINGLELINE | DT_NOPREFIX;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        DrawTextW(
            dc,
            utf16.as_ptr(),
            utf16.len() as i32,
            &mut rect,
            flags | DT_CALCRECT,
        );
        let padding = (2. * scale).ceil() as i32;
        let w = (rect.right + padding * 2).max(1);
        let h = (rect.bottom + padding * 2).max(1);
        if w > 16384 || i64::from(w) * i64::from(h) > 2_000_000 {
            SelectObject(dc, old_font);
            DeleteObject(font);
            DeleteDC(dc);
            return None;
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            SelectObject(dc, old_font);
            DeleteObject(font);
            DeleteDC(dc);
            return None;
        }
        let old_bitmap = SelectObject(dc, bitmap);
        std::ptr::write_bytes(bits, 0, (w * h * 4) as usize);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00ffffff);
        rect = RECT {
            left: padding,
            top: padding,
            right: w - padding,
            bottom: h - padding,
        };
        DrawTextW(dc, utf16.as_ptr(), utf16.len() as i32, &mut rect, flags);
        GdiFlush();
        let pixels = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize)
            .chunks_exact(4)
            .map(|p| {
                let coverage = p[0].max(p[1]).max(p[2]);
                egui::Color32::from_rgba_premultiplied(coverage, coverage, coverage, coverage)
            })
            .collect();
        SelectObject(dc, old_bitmap);
        DeleteObject(bitmap);
        SelectObject(dc, old_font);
        DeleteObject(font);
        DeleteDC(dc);
        Some(egui::ColorImage {
            size: [w as usize, h as usize],
            pixels,
        })
    }
}
#[derive(Clone)]
struct Entry {
    text: String,
    size: u32,
    scale: u32,
    texture: egui::TextureHandle,
    logical: egui::Vec2,
    pixels: usize,
}
#[derive(Clone, Default)]
struct Cache {
    entries: VecDeque<Entry>,
    pixels: usize,
}
fn texture(
    ctx: &egui::Context,
    text: &str,
    size: f32,
) -> Option<(egui::TextureHandle, egui::Vec2)> {
    if !needs_shaping(text) {
        return None;
    }
    let scale = (ctx.pixels_per_point() * 2.).clamp(1., 6.);
    let key = egui::Id::new("myanmar-shaped-label-cache");
    if let Some(entry) = ctx.data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cache>(key);
        let index = cache.entries.iter().position(|e| {
            e.text == text && e.size == size.to_bits() && e.scale == scale.to_bits()
        })?;
        let entry = cache.entries.remove(index)?;
        cache.entries.push_back(entry.clone());
        Some(entry)
    }) {
        return Some((entry.texture, entry.logical));
    }
    let image = render(text, size, scale)?;
    let pixels = image.size[0] * image.size[1];
    let logical = egui::vec2(image.size[0] as f32 / scale, image.size[1] as f32 / scale);
    let texture = ctx.load_texture("myanmar-shaped-label", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cache>(key);
        cache.pixels += pixels;
        cache.entries.push_back(Entry {
            text: text.into(),
            size: size.to_bits(),
            scale: scale.to_bits(),
            texture: texture.clone(),
            logical,
            pixels,
        });
        while cache.entries.len() > 64 || cache.pixels > 4_000_000 {
            if let Some(old) = cache.entries.pop_front() {
                cache.pixels -= old.pixels;
            } else {
                break;
            }
        }
    });
    Some((texture, logical))
}
pub fn button(ui: &egui::Ui, text: &str, frame: bool, sense: egui::Sense) -> egui::Button<'static> {
    let button = if let Some((texture, size)) = texture(ui.ctx(), text, 13.) {
        egui::Button::image(egui::Image::new((texture.id(), size)).tint(ui.visuals().text_color()))
    } else {
        egui::Button::new(text.to_owned())
    };
    button.frame(frame).sense(sense)
}
pub fn label(ui: &mut egui::Ui, text: &str, color: egui::Color32) -> egui::Response {
    if let Some((texture, size)) = texture(ui.ctx(), text, 13.) {
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(size.x.min(ui.available_width().max(1.)), size.y),
            egui::Sense::hover(),
        );
        paint_texture(ui.painter(), &texture, size, rect.min, color, rect.width());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), text)
        });
        response
    } else {
        ui.add(egui::Label::new(egui::RichText::new(text).color(color)).truncate())
    }
}
fn paint_texture(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    size: egui::Vec2,
    pos: egui::Pos2,
    color: egui::Color32,
    width: f32,
) {
    let clipped = size.x > width;
    let clip = egui::Rect::from_min_size(
        pos,
        egui::vec2(
            if clipped {
                (width - 13.).max(0.)
            } else {
                width
            },
            size.y,
        ),
    );
    painter
        .with_clip_rect(painter.clip_rect().intersect(clip))
        .image(
            texture.id(),
            egui::Rect::from_min_size(pos, size),
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            color,
        );
    if clipped {
        painter.text(
            pos + egui::vec2((width - 13.).max(0.), 0.),
            egui::Align2::LEFT_TOP,
            "…",
            egui::FontId::proportional(13.),
            color,
        );
    }
}
pub fn paint_at(
    ui: &egui::Ui,
    painter: &egui::Painter,
    text: &str,
    pos: egui::Pos2,
    color: egui::Color32,
    width: f32,
) -> bool {
    if let Some((texture, size)) = texture(ui.ctx(), text, 13.) {
        paint_texture(painter, &texture, size, pos, color, width);
        true
    } else {
        false
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    fn available() -> bool {
        true
    }
    #[test]
    fn native_shaping_keeps_marks_visible() {
        for text in [
            "မြန်မာစာစမ်းသပ်ချက်",
            "ကြိုဆိုပါတယ်",
            "Project opened: F:\\မြန်မာစာ.mc630",
        ] {
            let image = render(text, 13., 2.).unwrap();
            assert!(image.pixels.iter().any(|p| p.a() > 0));
            assert!(image
                .pixels
                .iter()
                .all(|p| p.r() == p.a() && p.g() == p.a() && p.b() == p.a()));
        }
    }
    #[test]
    fn mixed_filenames_escape_xml_and_scale_with_display_density() {
        if !available() {
            return;
        }
        let text = "မြန်မာ & <စမ်းသပ်> 'ဖိုင်'.mc630";
        let low = render(text, 13., 1.).unwrap();
        let high = render(text, 13., 2.).unwrap();
        assert!((high.size[0] as isize - 2 * low.size[0] as isize).abs() <= 8);
        assert!(low.pixels.iter().any(|p| p.a() > 0));
        assert!(!needs_shaping("Project 123.mc630"));
    }
    #[test]
    fn shaped_label_cache_is_bounded_and_reuses_identical_text() {
        if !available() {
            return;
        }
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let first = texture(ctx, "မြန်မာစာ.mc630", 13.).unwrap();
            let second = texture(ctx, "မြန်မာစာ.mc630", 13.).unwrap();
            assert_eq!(first.0.id(), second.0.id());
            for i in 0..80 {
                let _ = texture(ctx, &format!("မြန်မာစာ{i}.mc630"), 13.).unwrap();
            }
            ctx.data(|data| {
                let cache = data
                    .get_temp::<Cache>(egui::Id::new("myanmar-shaped-label-cache"))
                    .unwrap();
                assert!(cache.entries.len() <= 64);
                assert!(cache.pixels <= 4_000_000);
            });
        });
    }
}
