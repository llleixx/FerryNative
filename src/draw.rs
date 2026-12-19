use std::{cell::RefCell, collections::HashMap};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::HWND,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
        },
    },
};

pub const PAPER: u32 = 0xffffff;
pub const INK: u32 = 0x202023;
pub const MUTED: u32 = 0x6b6b73;
pub const BRAND: u32 = 0x0866d7;
pub const TEAL: u32 = 0x148453;
pub const WHITE: u32 = 0xffffff;
pub const SOFT: u32 = 0xf0f1f3;
pub const NAV: u32 = 0xf7f7f8;
fn color(v: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((v >> 16) & 255) as f32 / 255.,
        g: ((v >> 8) & 255) as f32 / 255.,
        b: (v & 255) as f32 / 255.,
        a: 1.,
    }
}
#[derive(Clone, Copy)]
pub struct Area(pub i32, pub i32, pub i32, pub i32);
impl Area {
    pub fn inside(self, x: i32, y: i32) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
    fn rect(self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.0 as f32,
            top: self.1 as f32,
            right: (self.0 + self.2) as f32,
            bottom: (self.1 + self.3) as f32,
        }
    }
}
struct Painter {
    rt: ID2D1RenderTarget,
    write: IDWriteFactory,
    brush: ID2D1SolidColorBrush,
    fonts: HashMap<(i32, u8), IDWriteTextFormat>,
    image: Option<(String, Option<ID2D1Bitmap>)>,
    size: (u32, u32, u32),
}
impl Painter {
    unsafe fn new(hwnd: HWND, size: (u32, u32, u32)) -> Result<Self> {
        let fac: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let rt = fac.CreateHwndRenderTarget(
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                dpiX: size.2 as f32,
                dpiY: size.2 as f32,
                ..Default::default()
            },
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U {
                    width: size.0,
                    height: size.1,
                },
                ..Default::default()
            },
        )?;
        Self::from_target(rt.into(), write, size)
    }
    unsafe fn from_target(
        rt: ID2D1RenderTarget,
        write: IDWriteFactory,
        size: (u32, u32, u32),
    ) -> Result<Self> {
        let brush = rt.CreateSolidColorBrush(&color(INK), None)?;
        Ok(Self {
            rt,
            brush,
            write,
            fonts: HashMap::new(),
            image: None,
            size,
        })
    }
    unsafe fn bitmap(&self, path: &str) -> Result<ID2D1Bitmap> {
        use windows::{
            core::PCWSTR,
            Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::*},
        };
        let fac: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let name: Vec<_> = path.encode_utf16().chain(Some(0)).collect();
        let decoder = fac.CreateDecoderFromFilename(
            PCWSTR(name.as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 64_000_000 {
            return Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            ));
        }
        let scale = (960. / w.max(h) as f64).min(1.);
        let scaled = fac.CreateBitmapScaler()?;
        scaled.Initialize(
            &frame,
            ((w as f64 * scale) as u32).max(1),
            ((h as f64 * scale) as u32).max(1),
            WICBitmapInterpolationModeLinear,
        )?;
        let convert = fac.CreateFormatConverter()?;
        convert.Initialize(
            &scaled,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        self.rt.CreateBitmapFromWicBitmap(&convert, None)
    }
    unsafe fn paint(&mut self, ops: &[Op]) -> Result<()> {
        if let Some(Op::Image(_, path)) = ops.iter().find(|x| matches!(x, Op::Image(..))) {
            if self.image.as_ref().map(|p| &p.0) != Some(path) {
                self.image = Some((path.clone(), self.bitmap(path).ok()));
            }
        } else {
            self.image = None;
        }
        self.rt.BeginDraw();
        self.rt.Clear(Some(&color(PAPER)));
        for op in ops {
            match op {
                Op::Block(a, r, c) => {
                    self.brush.SetColor(&color(*c));
                    self.rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: a.rect(),
                            radiusX: *r as f32,
                            radiusY: *r as f32,
                        },
                        &self.brush,
                    )
                }
                Op::Line(x, y, u, v, c) => {
                    self.brush.SetColor(&color(*c));
                    self.rt.DrawLine(
                        D2D_POINT_2F { x: *x, y: *y },
                        D2D_POINT_2F { x: *u, y: *v },
                        &self.brush,
                        1.05,
                        None,
                    );
                }
                Op::Image(a, _) => {
                    if let Some((_, Some(bmp))) = &self.image {
                        let sz = bmp.GetPixelSize();
                        let scale = (a.2 as f32 / sz.width as f32)
                            .min(a.3 as f32 / sz.height as f32)
                            .min(1.);
                        let w = (sz.width as f32 * scale).round() as i32;
                        let h = (sz.height as f32 * scale).round() as i32;
                        let r = Area(a.0 + (a.2 - w) / 2, a.1 + (a.3 - h) / 2, w, h).rect();
                        self.rt.DrawBitmap(
                            bmp,
                            Some(&r),
                            1.,
                            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                            None,
                        )
                    }
                }
                Op::Label(a, v, s, c, center) => {
                    let key = (*s, *center);
                    if let std::collections::hash_map::Entry::Vacant(entry) = self.fonts.entry(key)
                    {
                        let f = self.write.CreateTextFormat(
                            if *center == 3 {
                                w!("Segoe MDL2 Assets")
                            } else {
                                w!("Microsoft YaHei UI")
                            },
                            None,
                            if *s < 0 {
                                DWRITE_FONT_WEIGHT_SEMI_BOLD
                            } else {
                                DWRITE_FONT_WEIGHT_NORMAL
                            },
                            DWRITE_FONT_STYLE_NORMAL,
                            DWRITE_FONT_STRETCH_NORMAL,
                            s.abs() as f32,
                            w!("zh-CN"),
                        )?;
                        if *center == 4 {
                            f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                        } else {
                            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                            match *center {
                                1 | 3 => f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?,
                                2 => f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?,
                                _ => {}
                            }
                        }
                        entry.insert(f);
                    }
                    self.brush.SetColor(&color(*c));
                    let buf: Vec<u16> = v.encode_utf16().collect();
                    if !buf.is_empty() {
                        self.rt.DrawText(
                            &buf,
                            &self.fonts[&key],
                            &a.rect(),
                            &self.brush,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            DWRITE_MEASURING_MODE_NATURAL,
                        );
                    }
                }
            }
        }
        self.rt.EndDraw(None, None)
    }
}
enum Op {
    Block(Area, i32, u32),
    Label(Area, String, i32, u32, u8),
    Image(Area, String),
    Line(f32, f32, f32, f32, u32),
}
#[derive(Default)]
pub struct Screen(Vec<Op>);
impl Screen {
    pub fn fill(&mut self, a: Area, r: i32, c: u32) {
        self.0.push(Op::Block(a, r, c))
    }
    pub fn text(&mut self, a: Area, v: impl Into<String>, s: i32, c: u32) {
        self.0.push(Op::Label(a, v.into(), s, c, 0))
    }
    pub fn center(&mut self, a: Area, v: impl Into<String>, s: i32, c: u32) {
        self.0.push(Op::Label(a, v.into(), s, c, 1))
    }
    pub fn right(&mut self, a: Area, v: impl Into<String>, s: i32, c: u32) {
        self.0.push(Op::Label(a, v.into(), s, c, 2))
    }
    pub fn icon(&mut self, a: Area, glyph: char, size: i32, c: u32) {
        let x = a.0 as f32 + a.2 as f32 / 2.;
        let y = a.1 as f32 + a.3 as f32 / 2.;
        let ix = x.round() as i32;
        let iy = y.round() as i32;
        match glyph {
            '\u{e8a5}' => {
                let mut line = |l: f32, t: f32, r: f32, b: f32| {
                    self.0.push(Op::Line(x + l, y + t, x + r, y + b, c))
                };
                line(-4.6, -5.9, 0.6, -5.9);
                line(0.3, -6.0, 4.8, -1.8);
                line(4.6, -2., 4.6, 5.9);
                line(4.8, 5.9, -4.8, 5.9);
                line(-4.6, 6., -4.6, -6.3);
                line(0.3, -5.6, 0.3, -1.7);
                line(0., -1.9, 4.6, -1.9);
                for t in [0.4, 2.9] {
                    line(-2.6, t, 2.6, t);
                }
            }
            '\u{e721}' => {
                self.fill(Area(ix - 6, iy - 6, 9, 9), 5, c);
                self.fill(Area(ix - 5, iy - 5, 7, 7), 4, WHITE);
                self.0.push(Op::Line(x + 1.4, y + 1.4, x + 5.8, y + 5.8, c));
            }
            '\u{e89f}' | '\u{e8a0}' => {
                self.fill(Area(ix - 6, iy - 5, 13, 10), 2, c);
                self.fill(Area(ix - 5, iy - 4, 11, 8), 1, WHITE);
                self.fill(Area(ix + 2, iy - 4, 1, 8), 0, c);
            }
            _ => self.0.push(Op::Label(a, glyph.to_string(), size, c, 3)),
        }
    }
    pub fn wrap(&mut self, a: Area, v: impl Into<String>, s: i32, c: u32) {
        self.0.push(Op::Label(a, v.into(), s, c, 4))
    }
    pub fn image(&mut self, a: Area, path: &str) {
        self.0.push(Op::Image(a, path.to_owned()))
    }
    pub fn publish(self, h: HWND) {
        SURFACES.with(|s| s.borrow_mut().entry(h.0 as usize).or_default().0 = self);
    }
}
type Surfaces = HashMap<usize, (Screen, Option<Painter>)>;
thread_local! { static SURFACES:RefCell<Surfaces>=RefCell::new(HashMap::new()); }
pub fn release(h: HWND) {
    SURFACES.with(|s| s.borrow_mut().remove(&(h.0 as usize)));
}
pub unsafe fn paint(hwnd: HWND, size: (u32, u32, u32)) -> bool {
    SURFACES.with(|cell| {
        let mut surfaces = cell.borrow_mut();
        let (frame, p) = surfaces.entry(hwnd.0 as usize).or_default();
        if p.as_ref().map(|x| x.size) != Some(size) {
            *p = Painter::new(hwnd, size).ok();
        }
        if let Some(canvas) = p.as_mut() {
            if canvas.paint(&frame.0).is_ok() {
                return true;
            }
        }
        *p = None;
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::App, pb, view::View};
    use windows::Win32::{
        Graphics::{Dxgi::Common::*, Imaging::*},
        System::Com::*,
    };
    // Offscreen only. Native EDIT is represented by its empty cue text in snapshots.
    #[test]
    fn independent_frames() -> Result<()> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let (tx, _) = tokio::sync::mpsc::unbounded_channel();
            let mut a = App::new(HWND::default(), HWND::default(), false, true, tx.clone());
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64;
            a.online = true;
            a.hotkey = "Alt + V".into();
            a.status.lan_enabled = true;
            a.rows = [
                ("周五下午三点，会议室 A", 2),
                ("https://github.com/llleixx/FerryNative", 12),
                ("FerryNative", 36),
            ]
            .into_iter()
            .map(|(text, m)| pb::ClipRecord {
                kind: 1,
                is_link: text.starts_with("https://"),
                status: 1,
                text_preview: text.into(),
                created_at_unix: now - 60 * m,
                outgoing: true,
                ..Default::default()
            })
            .collect();
            let mut main = App::new(HWND::default(), HWND::default(), false, true, tx);
            main.h = HWND(1 as _);
            main.quick = false;
            main.rows = a.rows.clone();
            main.hotkey = a.hotkey.clone();
            main.online = true;
            main.status = a.status.clone();
            let mut settings = App::new(
                HWND::default(),
                HWND::default(),
                false,
                true,
                tokio::sync::mpsc::unbounded_channel().0,
            );
            settings.h = HWND(2 as _);
            settings.quick = false;
            settings.managed = true;
            settings.online = true;
            settings.hotkey = a.hotkey.clone();
            settings.bound = crate::prefs::Binding::parse("");
            settings.page = crate::view::SERVICE;
            settings.mode = 3;
            settings.cfg.service_mode = 1;
            settings.status.lan_enabled = true;
            settings.status.version = "2.17.0".into();
            let targets = View::default().paint(&settings);
            for (i, (r, _)) in targets.iter().enumerate() {
                assert!(r.0 >= 0 && r.1 >= 0 && r.0 + r.2 <= 860 && r.1 + r.3 <= 568);
                for (b, _) in targets.iter().skip(i + 1) {
                    assert!(
                        r.0 + r.2 <= b.0
                            || b.0 + b.2 <= r.0
                            || r.1 + r.3 <= b.1
                            || b.1 + b.3 <= r.1,
                        "overlapping controls {i}"
                    );
                }
            }
            View::default().paint(&main);
            let hits = View::default().paint(&a);
            assert_eq!(
                hits.iter()
                    .filter(|(_, x)| matches!(x, crate::view::Action::Use(_)))
                    .count(),
                3
            );
            for (app, w, h, filename) in [
                (&a, 840, 690, "picker"),
                (&main, 1290, 852, "main"),
                (&settings, 1290, 852, "service"),
            ] {
                let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
                let wic: IWICImagingFactory =
                    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
                let bitmap =
                    wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
                let rt = d2d.CreateWicBitmapRenderTarget(
                    &bitmap,
                    &D2D1_RENDER_TARGET_PROPERTIES {
                        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 144.,
                        dpiY: 144.,
                        ..Default::default()
                    },
                )?;
                let mut painter = Painter::from_target(
                    rt,
                    DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                    (w, h, 144),
                )?;
                let mut frame =
                    SURFACES.with(|c| c.borrow_mut().remove(&(app.h.0 as usize)).unwrap().0);
                if app.quick {
                    frame.text(Area(36, 12, 380, 24), "搜索", 14, 0xa0a0a8);
                } else if app.page == crate::view::SERVICE {
                    frame.text(
                        Area(229, 329, 575, 40),
                        "wss://example.org/signal",
                        15,
                        0xa0a0a8,
                    );
                } else {
                    frame.text(Area(256, 86, 502, 40), "输入文字或文件名", 15, 0xa0a0a8);
                }
                painter.paint(&frame.0)?;
                drop(painter);
                let mut pixels = vec![0u8; (w * h * 4) as usize];
                bitmap.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
                if app.quick {
                    let p = (132 * w + 595) as usize * 4;
                    assert_eq!(&pixels[p..p + 3], &[0xd7, 0x66, 0x08]);
                }
                if let Some(path) = std::env::var_os("FERRY_RENDER_DIR") {
                    std::fs::write(
                        std::path::PathBuf::from(path).join(format!("{filename}.bgra")),
                        pixels,
                    )
                    .unwrap();
                }
            }
            CoUninitialize();
        }
        Ok(())
    }
}
