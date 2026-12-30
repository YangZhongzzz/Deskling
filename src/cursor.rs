#![cfg(windows)]

use std::ptr::null_mut;

use windows::Win32::Foundation::{BOOL, HANDLE};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO,
    BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO};

use crate::sprite::Sprite;

pub const CURSOR_SIZE: u32 = 32;

pub struct PetCursor {
    pub hicon: HICON,
    hbm_mask: HBITMAP,
    hbm_color: HBITMAP,
}

impl PetCursor {
    pub fn new(base: &Sprite) -> PetCursor {
        unsafe {
            let w = CURSOR_SIZE;
            let h = CURSOR_SIZE;
            let mut pixels = vec![0u32; (w * h) as usize];
            let step_x = base.width / w;
            let step_y = base.height / h;
            for y in 0..h {
                let sy = (y * step_y).min(base.height - 1);
                for x in 0..w {
                    let sx = (x * step_x).min(base.width - 1);
                    pixels[(y * w + x) as usize] = base.pixels[(sy * base.width + sx) as usize];
                }
            }

            let screen_dc = GetDC(None);
            let header = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: h as i32,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            };
            let info = BITMAPINFO {
                bmiHeader: header,
                bmiColors: [Default::default(); 1],
            };
            let mut bits: *mut core::ffi::c_void = null_mut();
            let hbm_color = CreateDIBSection(
                screen_dc,
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE::default(),
                0,
            )
            .expect("CreateDIBSection failed for cursor");
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, pixels.len());
            let _ = ReleaseDC(None, screen_dc);

            let mask_bytes = vec![0u8; ((w * h) / 8) as usize];
            let hbm_mask = CreateBitmap(
                w as i32,
                h as i32,
                1,
                1,
                Some(mask_bytes.as_ptr() as *const core::ffi::c_void),
            );

            let icon_info = ICONINFO {
                fIcon: BOOL(0),
                xHotspot: w / 2,
                yHotspot: h / 2,
                hbmMask: hbm_mask,
                hbmColor: hbm_color,
            };
            let hicon = CreateIconIndirect(&icon_info).expect("CreateIconIndirect failed");

            PetCursor {
                hicon,
                hbm_mask,
                hbm_color,
            }
        }
    }

    pub fn destroy(self) {
        unsafe {
            let _ = DestroyIcon(self.hicon);
            let _ = DeleteObject(HGDIOBJ(self.hbm_mask.0));
            let _ = DeleteObject(HGDIOBJ(self.hbm_color.0));
        }
    }
}
