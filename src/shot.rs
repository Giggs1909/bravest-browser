//! Viewport screenshot: GDI PrintWindow of the content area, written as PNG
//! with a stored-deflate encoder so no image crate is pulled in.

use std::path::{Path, PathBuf};

#[cfg(windows)]
mod win {
    use core::ffi::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn PrintWindow(hwnd: *mut c_void, hdc: *mut c_void, flags: u32) -> i32;
        pub fn GetAncestor(hwnd: *mut c_void, flags: u32) -> *mut c_void;
        pub fn GetWindowRect(hwnd: *mut c_void, rect: *mut RECT) -> i32;
        pub fn GetClientRect(hwnd: *mut c_void, rect: *mut RECT) -> i32;
        pub fn ClientToScreen(hwnd: *mut c_void, pt: *mut POINT) -> i32;
        pub fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        pub fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        pub fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        pub fn CreateCompatibleBitmap(hdc: *mut c_void, cx: i32, cy: i32) -> *mut c_void;
        pub fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
        pub fn DeleteObject(obj: *mut c_void) -> i32;
        pub fn DeleteDC(hdc: *mut c_void) -> i32;
        pub fn BitBlt(
            dst: *mut c_void,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            src: *mut c_void,
            sx: i32,
            sy: i32,
            rop: u32,
        ) -> i32;
        pub fn GetDIBits(
            hdc: *mut c_void,
            bmp: *mut c_void,
            start: u32,
            lines: u32,
            bits: *mut c_void,
            info: *mut BITMAPINFO,
            usage: u32,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetLocalTime(st: *mut SYSTEMTIME);
    }

    #[repr(C)]
    pub struct RECT {
        pub l: i32,
        pub t: i32,
        pub r: i32,
        pub b: i32,
    }
    #[repr(C)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }
    #[repr(C)]
    pub struct SYSTEMTIME {
        pub y: u16,
        pub mo: u16,
        pub dow: u16,
        pub d: u16,
        pub h: u16,
        pub mi: u16,
        pub s: u16,
        pub ms: u16,
    }
    #[repr(C)]
    pub struct BITMAPINFOHEADER {
        pub size: u32,
        pub w: i32,
        pub h: i32,
        pub planes: u16,
        pub bpp: u16,
        pub compression: u32,
        pub size_image: u32,
        pub xppm: i32,
        pub yppm: i32,
        pub used: u32,
        pub important: u32,
    }
    #[repr(C)]
    pub struct BITMAPINFO {
        pub hdr: BITMAPINFOHEADER,
        pub colors: [u32; 1],
    }
}

/// Capture the window under `child` (any HWND of the process) minus `skip_top`
/// physical pixels of chrome, and write `bravest-shot-<date>-<time>.png` in
/// `dir`. Returns the file written.
#[cfg(windows)]
pub fn capture(
    child: *mut core::ffi::c_void,
    skip_top: i32,
    dir: &Path,
) -> Result<PathBuf, String> {
    use win::*;
    unsafe {
        // GA_ROOT = 2: the chrome webview is a child of the browser window.
        let hwnd = GetAncestor(child, 2);
        if hwnd.is_null() {
            return Err("no top-level window".into());
        }
        let (mut wr, mut cr) = (
            RECT {
                l: 0,
                t: 0,
                r: 0,
                b: 0,
            },
            RECT {
                l: 0,
                t: 0,
                r: 0,
                b: 0,
            },
        );
        GetWindowRect(hwnd, &mut wr);
        GetClientRect(hwnd, &mut cr);
        let (ww, wh) = (wr.r - wr.l, wr.b - wr.t);
        let mut origin = POINT { x: 0, y: 0 };
        ClientToScreen(hwnd, &mut origin);
        let off_x = origin.x - wr.l;
        let off_y = origin.y - wr.t;
        let cw = cr.r - cr.l;
        let ch = cr.b - cr.t - skip_top;
        if ww <= 0 || wh <= 0 || cw <= 0 || ch <= 0 {
            return Err("window or content rect empty".into());
        }

        let screen = GetDC(core::ptr::null_mut());
        let full_dc = CreateCompatibleDC(screen);
        let full_bmp = CreateCompatibleBitmap(screen, ww, wh);
        let old_full = SelectObject(full_dc, full_bmp);
        // PW_RENDERFULLCONTENT = 2: asks DWM for the composed frame, which is
        // the only way WebView2's DirectComposition output shows up here.
        let printed = PrintWindow(hwnd, full_dc, 2) != 0;

        let crop_dc = CreateCompatibleDC(screen);
        let crop_bmp = CreateCompatibleBitmap(screen, cw, ch);
        let old_crop = SelectObject(crop_dc, crop_bmp);
        // SRCCOPY
        let mut ok = printed
            && BitBlt(
                crop_dc,
                0,
                0,
                cw,
                ch,
                full_dc,
                off_x,
                off_y + skip_top,
                0x00CC_0020,
            ) != 0;

        let mut buf = vec![0u8; cw as usize * ch as usize * 4];
        let mut bi = BITMAPINFO {
            hdr: BITMAPINFOHEADER {
                size: 40,
                w: cw,
                h: -ch, // top-down rows
                planes: 1,
                bpp: 32,
                compression: 0,
                size_image: 0,
                xppm: 0,
                yppm: 0,
                used: 0,
                important: 0,
            },
            colors: [0],
        };
        let mut lines = 0;
        if ok {
            SelectObject(crop_dc, old_crop); // GetDIBits wants the bitmap unselected
            lines = GetDIBits(
                crop_dc,
                crop_bmp,
                0,
                ch as u32,
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                &mut bi,
                0,
            );
            if lines == 0 || buf.iter().step_by(4096).all(|&b| b == 0) {
                ok = false; // PrintWindow gave a black frame: grab the screen instead
            }
            SelectObject(crop_dc, crop_bmp);
        }
        if !ok {
            let sx = wr.l + off_x;
            let sy = wr.t + off_y + skip_top;
            ok = BitBlt(crop_dc, 0, 0, cw, ch, screen, sx, sy, 0x00CC_0020) != 0;
            SelectObject(crop_dc, old_crop);
            if ok {
                lines = GetDIBits(
                    crop_dc,
                    crop_bmp,
                    0,
                    ch as u32,
                    buf.as_mut_ptr() as *mut core::ffi::c_void,
                    &mut bi,
                    0,
                );
            }
        }
        SelectObject(full_dc, old_full);
        DeleteObject(full_bmp);
        DeleteDC(full_dc);
        SelectObject(crop_dc, old_crop);
        DeleteObject(crop_bmp);
        DeleteDC(crop_dc);
        ReleaseDC(core::ptr::null_mut(), screen);

        if !ok || lines == 0 {
            return Err("capture failed".into());
        }

        let mut rgb = Vec::with_capacity(cw as usize * ch as usize * 3);
        for px in buf.chunks_exact(4) {
            rgb.push(px[2]);
            rgb.push(px[1]);
            rgb.push(px[0]);
        }

        let mut st = SYSTEMTIME {
            y: 0,
            mo: 0,
            dow: 0,
            d: 0,
            h: 0,
            mi: 0,
            s: 0,
            ms: 0,
        };
        GetLocalTime(&mut st);
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!(
            "bravest-shot-{:04}{:02}{:02}-{:02}{:02}{:02}.png",
            st.y, st.mo, st.d, st.h, st.mi, st.s
        ));
        write_png(&path, cw as u32, ch as u32, &rgb)?;
        Ok(path)
    }
}

/// Minimal truecolour PNG writer. Deflate "stored" blocks: no compression,
/// no dependencies, a viewport shot is a few MB.
fn write_png(path: &Path, w: u32, h: u32, rgb: &[u8]) -> Result<(), String> {
    let mut out: Vec<u8> = Vec::with_capacity(rgb.len() + 64 * 1024);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit, truecolour RGB
    write_chunk(&mut out, b"IHDR", &ihdr);

    let row = w as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * h as usize);
    for r in rgb.chunks_exact(row) {
        raw.push(0); // filter: None
        raw.extend_from_slice(r);
    }
    let mut z = Vec::with_capacity(raw.len() + raw.len() / 65535 * 5 + 16);
    z.push(0x78);
    z.push(0x01);
    let mut pos = 0usize;
    while pos < raw.len() {
        let n = (raw.len() - pos).min(65535);
        let last = pos + n >= raw.len();
        z.push(if last { 1 } else { 0 }); // BFINAL | BTYPE=stored
        z.extend_from_slice(&(n as u16).to_le_bytes());
        z.extend_from_slice(&(!(n as u16)).to_le_bytes());
        z.extend_from_slice(&raw[pos..pos + n]);
        pos += n;
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    write_chunk(&mut out, b"IDAT", &z);
    write_chunk(&mut out, b"IEND", &[]);
    std::fs::write(path, &out).map_err(|e| e.to_string())
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_in = Vec::with_capacity(4 + data.len());
    crc_in.extend_from_slice(kind);
    crc_in.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, slot) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    // A PNG reader would need inflate; instead verify the fixed framing a
    // decoder checks first: magic, IHDR fields, every stored block's LEN/NLEN
    // pair, and the chunk CRCs.
    #[test]
    fn png_framing_is_valid() {
        let dir = std::env::temp_dir().join("bravest-shot-test");
        let _ = std::fs::remove_dir_all(&dir);
        let rgb = vec![255u8, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9];
        let path = dir.join("t.png");
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&path, 2, 2, &rgb).unwrap();
        let png = std::fs::read(&path).unwrap();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        // IHDR payload at 16..29
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 2);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 2);
        // Walk chunks checking CRCs.
        let mut i = 8;
        while i < png.len() {
            let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
            let end = i + 8 + len;
            let want = u32::from_be_bytes(png[end..end + 4].try_into().unwrap());
            assert_eq!(crc32(&png[i + 4..end]), want);
            i = end + 4;
        }
        assert_eq!(i, png.len());
        // IDAT payload: zlib header, then a stored block with LEN == NLEN.
        let idat = png
            .windows(4)
            .position(|w| w == b"IDAT")
            .expect("IDAT present");
        let d = &png[idat + 4..];
        assert_eq!(&d[..2], &[0x78, 0x01]);
        let len = u16::from_le_bytes([d[3], d[4]]);
        let nlen = u16::from_le_bytes([d[5], d[6]]);
        assert_eq!(nlen, !len);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
