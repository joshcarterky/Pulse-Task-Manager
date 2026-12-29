use super::*;
use windows_sys::Win32::Graphics::GdiPlus as gp;
use windows_sys::Win32::UI::Shell::{SHDefExtractIconW, SHFILEINFOW, SHGFI_ICON, SHGetFileInfoW};
pub const FG: u32 = 0xedf1f4;
pub const DIM: u32 = 0xabb5bf;
pub const BG: u32 = 0x121518;
pub const PANEL: u32 = 0x1b1f23;
pub const LINE: u32 = 0x33393f;
pub const CYAN: u32 = 0x79c6fa;
pub const PURPLE: u32 = 0xb1aaed;
pub const MINT: u32 = 0x77d4b0;
pub const ORANGE: u32 = 0xeeb474;
pub const BTN: u32 = 0x2a3036;
pub const SIDE: u32 = 0x181b1e;
pub const HOVER: u32 = 0x303941;
pub const SELECTED: u32 = 0x233b4c;
pub fn rgb(c: u32) -> u32 {
    (c & 255) << 16 | c & 65280 | c >> 16
}
#[derive(Copy, Clone, Default, Debug, PartialEq)]
pub struct R(pub i32, pub i32, pub i32, pub i32);
impl R {
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
    pub fn pad(self, p: i32) -> Self {
        Self(self.0 + p, self.1 + p, self.2 - 2 * p, self.3 - 2 * p)
    }
}
#[derive(Default)]
pub struct Resources {
    pub scale: f64,
    brand: HashMap<i32, HICON>,
    fonts: HashMap<(i32, u8), HFONT>,
    icons: HashMap<i32, HashMap<String, HICON>>,
}
impl Drop for Resources {
    fn drop(&mut self) {
        unsafe {
            for icon in self.brand.values() {
                DestroyIcon(*icon);
            }
            for f in self.fonts.values() {
                DeleteObject(*f);
            }
            for i in self.icons.values().flat_map(|v| v.values()) {
                if !i.is_null() {
                    DestroyIcon(*i);
                }
            }
        }
    }
}
impl Resources {
    fn icon_for(&mut self, path: &str, size: i32) -> HICON {
        let cache = self.icons.entry(size).or_default();
        if let Some(h) = cache.get(path) {
            return *h;
        }
        if cache.len() >= 256 {
            for (_, h) in cache.drain() {
                if !h.is_null() {
                    unsafe {
                        DestroyIcon(h);
                    }
                }
            }
        }
        let file = wide(path);
        let mut h = null_mut();
        unsafe {
            SHDefExtractIconW(file.as_ptr(), 0, 0, &mut h, null_mut(), size as u32);
            if h.is_null() {
                let mut info: SHFILEINFOW = zeroed();
                if SHGetFileInfoW(
                    file.as_ptr(),
                    0,
                    &mut info,
                    size_of_val(&info) as u32,
                    SHGFI_ICON,
                ) != 0
                {
                    h = info.hIcon;
                }
            }
        }
        cache.insert(path.to_owned(), h);
        h
    }

    pub fn px(&self, n: i32) -> i32 {
        (self.scale * n as f64).round() as i32
    }
    pub fn font(&mut self, size: i32, kind: u8) -> HFONT {
        let h = self.px(size);
        *self.fonts.entry((h, kind)).or_insert_with(|| unsafe {
            CreateFontW(
                -h,
                0,
                0,
                0,
                if kind == 1 { 600 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                if kind == 2 {
                    w!("Segoe Fluent Icons")
                } else {
                    w!("Segoe UI")
                },
            )
        })
    }
}
pub struct Canvas<'a> {
    pub dc: HDC,
    pub res: &'a mut Resources,
}
impl Canvas<'_> {
    pub fn raw(&self, R(x, y, w, h): R) -> RECT {
        RECT {
            left: self.res.px(x),
            top: self.res.px(y),
            right: self.res.px(x + w),
            bottom: self.res.px(y + h),
        }
    }
    pub fn clip(&self, r: R) -> i32 {
        unsafe {
            let t = self.raw(r);
            let s = SaveDC(self.dc);
            IntersectClipRect(self.dc, t.left, t.top, t.right, t.bottom);
            s
        }
    }
    pub fn restore(&self, i: i32) {
        unsafe {
            RestoreDC(self.dc, i);
        }
    }
    pub fn rect(&self, r: R, fill: u32, stroke: u32, radius: i32) {
        if r.2 <= 0 || r.3 <= 0 {
            return;
        }
        let t = self.raw(r);
        unsafe {
            let b = SelectObject(self.dc, GetStockObject(DC_BRUSH));
            let p = SelectObject(self.dc, GetStockObject(DC_PEN));
            SetDCBrushColor(self.dc, rgb(fill));
            SetDCPenColor(self.dc, rgb(stroke));
            let rad = self.res.px(radius * 2);
            if radius == 0 {
                FillRect(self.dc, &t, GetStockObject(DC_BRUSH));
            } else {
                RoundRect(self.dc, t.left, t.top, t.right, t.bottom, rad, rad);
            }
            SelectObject(self.dc, p);
            SelectObject(self.dc, b);
        }
    }
    pub fn fill(&self, r: R, color: u32) {
        self.rect(r, color, color, 0)
    }
    pub fn card(&self, r: R) {
        self.rect(r, PANEL, LINE, 5)
    }
    pub fn right(&mut self, r: R, s: &str, size: i32, color: u32, kind: u8) {
        self.label(
            r,
            s,
            size,
            color,
            kind,
            DT_SINGLELINE | DT_RIGHT | DT_VCENTER | DT_END_ELLIPSIS,
        );
    }
    pub fn text(&mut self, r: R, s: &str, size: i32, c: u32, k: u8) {
        self.label(
            r,
            s,
            size,
            c,
            k,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
    }
    pub fn center(&mut self, r: R, s: &str, size: i32, c: u32, k: u8) {
        self.label(
            r,
            s,
            size,
            c,
            k,
            DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_END_ELLIPSIS,
        );
    }
    pub fn label(&mut self, r: R, s: &str, size: i32, c: u32, k: u8, flags: u32) -> i32 {
        if s.is_empty() || r.2 <= 0 {
            return 0;
        }
        let mut t = self.raw(r);
        let mut v: Vec<_> = s.encode_utf16().collect();
        unsafe {
            let old = SelectObject(self.dc, self.res.font(size, k));
            SetBkMode(self.dc, TRANSPARENT as i32);
            SetTextColor(self.dc, rgb(c));
            let h = DrawTextW(
                self.dc,
                v.as_mut_ptr(),
                v.len() as i32,
                &mut t,
                flags | DT_NOPREFIX,
            );
            SelectObject(self.dc, old);
            (h as f64 / self.res.scale).ceil() as i32
        }
    }
    pub fn icon(&mut self, r: R, path: &str) {
        let size = self.res.px(r.2).clamp(16, 256);
        let h = if path.as_bytes().get(1) == Some(&b':') {
            self.res.icon_for(path, size)
        } else {
            null_mut()
        };
        if h.is_null() {
            self.center(r, "\u{ecaa}", r.2, CYAN, 2)
        } else {
            let t = self.raw(r);
            unsafe {
                DrawIconEx(
                    self.dc,
                    t.left,
                    t.top,
                    h,
                    size,
                    size,
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
            }
        }
    }
    pub fn plot(
        &self,
        R(x, y, w, h): R,
        v: &[f64],
        cap: usize,
        c: u32,
        grid: bool,
        pick: Option<usize>,
    ) {
        if h < 5 || w < 2 {
            return;
        }
        if grid {
            for i in 0..=4 {
                self.fill(R(x, y + 2 + i * (h - 4) / 4, w, 1), LINE)
            }
        }
        let cap = cap.max(v.len()).max(2);
        let mut pts = Vec::new();
        let mut dot = None;
        let p = |a: i32, b: i32| gp::Point {
            X: self.res.px(a),
            Y: self.res.px(b),
        };
        unsafe {
            let mut g = null_mut();
            if gp::GdipCreateFromHDC(self.dc, &mut g) != 0 {
                return;
            }
            gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
            let mut pen = null_mut();
            let mut grad = null_mut();
            gp::GdipCreatePen1(
                0xff000000 | c,
                if grid { 2.0 } else { 1.6 } * self.res.scale as f32,
                gp::UnitPixel,
                &mut pen,
            );
            gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
            gp::GdipCreateLineBrushI(
                &p(x, y),
                &p(x, y + h),
                0x30000000 | c,
                c,
                gp::WrapModeTile,
                &mut grad,
            );
            for (i, n) in v.iter().chain(std::iter::once(&f64::NAN)).enumerate() {
                if n.is_finite() {
                    let a = x
                        + (((cap - v.len() + i) * w as usize) as f64 / (cap - 1) as f64).round()
                            as i32;
                    let b =
                        y + 2 + ((1. - n.clamp(0., 100.) / 100.) * (h - 4) as f64).round() as i32;
                    pts.push(p(a, b));
                    if pick == Some(i) {
                        dot = Some((a, b));
                    }
                } else if !pts.is_empty() {
                    let n = pts.len();
                    let last = pts[n - 1];
                    let base = self.res.px(y + h - 2);
                    pts.push(gp::Point { X: last.X, Y: base });
                    pts.push(gp::Point {
                        X: pts[0].X,
                        Y: base,
                    });
                    if n >= 2 {
                        gp::GdipFillPolygonI(g, grad.cast(), pts.as_ptr(), pts.len() as i32, 0);
                        gp::GdipDrawLinesI(g, pen, pts.as_ptr(), n as i32);
                    }
                    let r = self.res.px(1);
                    gp::GdipDrawEllipseI(g, pen, last.X - r, last.Y - r, r * 2, r * 2);
                    pts.clear();
                }
            }
            gp::GdipDeleteBrush(grad.cast());
            gp::GdipDeletePen(pen);
            gp::GdipDeleteGraphics(g);
        }
        if let Some((a, b)) = dot {
            self.fill(R(a, y, 1, h), c);
            self.rect(R(a - 5, b - 5, 11, 11), FG, c, 6)
        }
    }
}
pub fn init() -> usize {
    unsafe {
        let mut t = 0;
        let mut input: gp::GdiplusStartupInput = zeroed();
        input.GdiplusVersion = 1;
        gp::GdiplusStartup(&mut t, &input, null_mut());
        t
    }
}
pub fn shutdown(t: usize) {
    unsafe { gp::GdiplusShutdown(t) }
}

#[test]
fn dpi_icons() {
    let file = format!(r"{}\explorer.exe", std::env::var("WINDIR").unwrap());
    let mut resources = Resources::default();
    for size in [24, 30, 32, 36, 48, 64] {
        let h = resources.icon_for(&file, size);
        assert!(!h.is_null());
        assert_eq!(h, resources.icon_for(&file, size));
        unsafe {
            let mut info: ICONINFO = zeroed();
            assert_ne!(GetIconInfo(h, &mut info), 0);
            let mut bm: BITMAP = zeroed();
            GetObjectW(
                info.hbmColor,
                size_of_val(&bm) as i32,
                std::ptr::from_mut(&mut bm).cast(),
            );
            DeleteObject(info.hbmMask);
            DeleteObject(info.hbmColor);
            assert_eq!((bm.bmWidth, bm.bmHeight), (size, size));
        }
    }
}

// Resource 101 is also the first icon group used by Explorer.
pub fn pulse_icon(size: i32) -> HICON {
    unsafe {
        LoadImageW(
            GetModuleHandleW(null()),
            101usize as *const u16,
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
    }
}
impl Canvas<'_> {
    pub fn brand(&mut self, r: R) {
        let size = self.res.px(r.2);
        let icon = *self
            .res
            .brand
            .entry(size)
            .or_insert_with(|| pulse_icon(size));
        let t = self.raw(r);
        unsafe {
            DrawIconEx(
                self.dc,
                t.left,
                t.top,
                icon,
                size,
                size,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }
    pub fn app_icon(&mut self, r: R, e: &Row) {
        if !e.path.is_empty() {
            self.icon(r, &e.path);
            return;
        }
        let initial = friendly(&e.name)
            .chars()
            .next()
            .unwrap_or('?')
            .to_ascii_uppercase();
        let ink = [CYAN, MINT, PURPLE, ORANGE][initial as usize % 4];
        self.rect(r, BTN, LINE, 3);
        self.center(r, &initial.to_string(), (r.2 * 2 / 3).max(11), ink, 1);
    }
}

#[test]
fn pulse_brand_sizes() {
    for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let h = pulse_icon(size);
        assert!(!h.is_null(), "missing Pulse icon at {size}");
        unsafe {
            let mut info: ICONINFO = zeroed();
            assert_ne!(GetIconInfo(h, &mut info), 0);
            let mut bm: BITMAP = zeroed();
            GetObjectW(
                info.hbmColor,
                size_of_val(&bm) as i32,
                std::ptr::from_mut(&mut bm).cast(),
            );
            DeleteObject(info.hbmMask);
            DeleteObject(info.hbmColor);
            DestroyIcon(h);
            assert_eq!((bm.bmWidth, bm.bmHeight, bm.bmBitsPixel), (size, size, 32));
        }
    }
}
