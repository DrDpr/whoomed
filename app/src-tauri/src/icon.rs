//! An app's own icon, read from its .exe. Only apps that are running have one to show.
use whoomed_pc::processes::processes;
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::CloseHandle,
        Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS},
        System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION},
        UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO},
    },
};

pub const SIZE: i32 = 48;

/// SIZE x SIZE pixels, RGBA. None when the app is gone, can't be asked, or has no icon.
pub fn of(name: &str) -> Option<Vec<u8>> {
    let all = processes().ok()?;
    all.iter().filter(|p| p.name.eq_ignore_ascii_case(name)).take(4).find_map(|p| pixels(&path(p.pid)?))
}

fn path(pid: u32) -> Option<[u16; 260]> {
    let (mut buf, mut n) = ([0u16; 260], 259u32); // PrivateExtractIconsW takes no longer path
    // SAFETY: the buffer and its length match, and the handle is closed once.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        ok.ok()?;
    }
    Some(buf)
}

fn pixels(path: &[u16; 260]) -> Option<Vec<u8>> {
    let mut icons = [HICON::default()];
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    // SAFETY: the pixel buffer is as large as the bitmap asked for, and every object made here is freed.
    unsafe {
        if PrivateExtractIconsW(path, 0, SIZE, SIZE, Some(&mut icons), None, 0) != 1 || icons[0].is_invalid() { return None }
        let mut info = ICONINFO::default();
        let got = GetIconInfo(icons[0], &mut info);
        let _ = DestroyIcon(icons[0]);
        got.ok()?;
        let mut head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: SIZE, biHeight: -SIZE, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None);
        let rows = GetDIBits(dc, info.hbmColor, 0, SIZE as u32, Some(px.as_mut_ptr().cast()), &mut head, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        if rows != SIZE { return None }
    }
    for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
    // Icons from before Windows XP have no transparency saved; a blank square is worse than the letter.
    px.chunks_exact(4).any(|p| p[3] > 0).then_some(px)
}

#[cfg(test)]
mod tests {
    #[test]
    fn explorer_has_an_icon_and_a_made_up_app_does_not() {
        assert_eq!(super::of("explorer").map(|p| p.len()), Some(48 * 48 * 4));
        assert!(super::of("no such app").is_none());
    }
}
