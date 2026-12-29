use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::*, UI::WindowsAndMessaging::*,
};
struct Fields {
    email: *mut u16,
    secret: *mut u16,
    background: HBRUSH,
    input: HBRUSH,
}
unsafe extern "system" fn dialog(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, l);
            SendDlgItemMessageW(
                hwnd,
                14,
                0xC5,
                if GetDlgItem(hwnd, 12).is_null() {
                    6
                } else {
                    256
                },
                0,
            );
            SendDlgItemMessageW(hwnd, 12, 0xC5, 256, 0);
            return 1;
        }
        let Some(f) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Fields).as_ref() else {
            return 0;
        };
        match msg {
            WM_DRAWITEM if w == 1 || w == 2 => {
                let item = &*(l as *const windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT);
                let mut rect = item.rcItem;
                let brush = CreateSolidBrush(if item.itemState & 1 != 0 { 0x00312556 } else if w == 1 { 0x003828c9 } else { 0x00403a38 });
                FillRect(item.hDC, &rect, f.background);
                let old = SelectObject(item.hDC, brush);
                let pen = SelectObject(item.hDC, GetStockObject(NULL_PEN));
                RoundRect(item.hDC, 0, 0, rect.right, rect.bottom, 14, 14);
                SelectObject(item.hDC, pen);
                SelectObject(item.hDC, old);
                DeleteObject(brush);
                let mut caption = [0u16; 48];
                let n = GetWindowTextW(item.hwndItem, caption.as_mut_ptr(), 48);
                SetBkMode(item.hDC, TRANSPARENT as i32);
                SetTextColor(item.hDC, 0xffffff);
                DrawTextW(item.hDC, caption.as_ptr(), n, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                if item.itemState & 16 != 0 { InflateRect(&mut rect,-4,-4); DrawFocusRect(item.hDC,&rect); }
                return 1;
            }
            WM_CTLCOLORDLG => return f.background as isize,
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let dc = w as HDC;
                SetTextColor(
                    dc,
                    if GetDlgCtrlID(l as HWND) == 9 {
                        0x008380ff
                    } else {
                        0x00faf7fa
                    },
                );
                let edit = msg == WM_CTLCOLOREDIT;
                SetBkColor(dc, if edit { 0x00121011 } else { 0x00231c21 });
                return if edit { f.input } else { f.background } as isize;
            }
            WM_COMMAND if w & 0xffff == 1 => {
                if !GetDlgItem(hwnd, 12).is_null() {
                    GetDlgItemTextW(hwnd, 12, f.email, 257);
                }
                GetDlgItemTextW(hwnd, 14, f.secret, 257);
                EndDialog(hwnd, 1);
                return 1;
            }
            WM_COMMAND if w & 0xffff == 2 => {
                EndDialog(hwnd, 2);
                return 1;
            }
            WM_CLOSE => {
                EndDialog(hwnd, 2);
                return 1;
            }
            _ => (),
        }
        0
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bm_prompt(
    second: u32,
    email: *mut u16,
    secret: *mut u16,
    capacity: u32,
) -> u32 {
    unsafe {
        if capacity != 257 || email.is_null() || secret.is_null() {
            return 1;
        }
        let mut module = std::ptr::null_mut();
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            dialog as *const u16,
            &mut module,
        ) == 0
        {
            return 1;
        }
        let mut f = Fields {
            email,
            secret,
            background: CreateSolidBrush(0x00231c21),
            input: CreateSolidBrush(0x00121011),
        };
        let result = DialogBoxParamW(
            module,
            if second == 0 { 101usize } else { 102usize } as *const u16,
            std::ptr::null_mut(),
            Some(dialog),
            &mut f as *mut Fields as isize,
        );
        DeleteObject(f.background);
        DeleteObject(f.input);
        match result {
            1 => 0,
            2 => 1223,
            _ => 1,
        }
    }
}
