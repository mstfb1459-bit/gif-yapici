//! Dosyayı panoya koyar: sohbet penceresine yapıştırınca GIF olarak gider.
use corseus_ortak::win::genis;
use std::{path::Path, ptr::null_mut, time::Duration};
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

const CF_HDROP: u32 = 15;
pub fn dosya(y: &Path) -> bool {
    let mut ad = genis(&y.to_string_lossy());
    ad.push(0);
    // DROPFILES: metnin yeri, nokta, alan, geniş harf.
    let bas: [u32; 5] = [20, 0, 0, 0, 1];
    unsafe {
        if !(0..10).any(|_| {
            let a = OpenClipboard(null_mut()) != 0;
            if !a {
                std::thread::sleep(Duration::from_millis(15));
            }
            a
        }) {
            return false;
        }
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, 20 + ad.len() * 2);
        let p = GlobalLock(h).cast::<u8>();
        let tamam = !p.is_null() && {
            p.copy_from_nonoverlapping(bas.as_ptr().cast(), 20);
            p.add(20).copy_from_nonoverlapping(ad.as_ptr().cast(), ad.len() * 2);
            GlobalUnlock(h);
            !SetClipboardData(CF_HDROP, h).is_null()
        };
        CloseClipboard();
        tamam
    }
}