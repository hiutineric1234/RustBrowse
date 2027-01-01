//! Opt-in check against the registered Flow DLL. Run on a disposable
//! inactive desktop, with Flow already in English. Never switch modes.
use super::{index, results};
use crate::edit;
use windows::{
    core::{w, Interface, Result, GUID, HSTRING},
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::*},
        UI::{
            Controls::EM_GETSEL, Input::KeyboardAndMouse::*, TextServices::*,
            WindowsAndMessaging::*,
        },
    },
};

const FLOW: GUID = GUID::from_u128(0x7d7e374d_6d9e_40fb_adaf_ccd3d1606213);

unsafe fn pump() {
    let mut msg = MSG::default();
    for _ in 0..128 {
        if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            break;
        }
        DispatchMessageW(&msg);
    }
}

unsafe fn press(
    sink: &ITfKeyEventSink,
    ctx: &ITfContext,
    hwnd: HWND,
    key: u32,
    ch: Option<u8>,
) -> Result<bool> {
    assert_eq!(GetFocus(), hwnd);
    assert_eq!(ctx.GetActiveView()?.GetWnd()?, hwnd);
    let scan = MapVirtualKeyW(key, MAPVK_VK_TO_VSC);
    let down = LPARAM((1 | (scan << 16)) as isize);
    let up = LPARAM((0xc000_0001u32 | (scan << 16)) as isize);
    let w = WPARAM(key as usize);
    let eaten =
        sink.OnTestKeyDown(ctx, w, down)?.as_bool() && sink.OnKeyDown(ctx, w, down)?.as_bool();
    if let Some(ch) = ch.filter(|_| !eaten) {
        SendMessageW(hwnd, WM_CHAR, Some(WPARAM(ch as usize)), Some(down));
    }
    if sink.OnTestKeyUp(ctx, w, up)?.as_bool() {
        let _ = sink.OnKeyUp(ctx, w, up)?;
    }
    Ok(eaten)
}
unsafe fn expect_field(field: HWND, text: &str) {
    assert!(!edit::composing());
    assert_eq!(edit::submitted_text(field).as_deref(), Some(text));
    let (mut a, mut b) = (0u32, 0u32);
    SendMessageW(
        field,
        EM_GETSEL,
        Some(WPARAM((&mut a as *mut u32) as usize)),
        Some(LPARAM((&mut b as *mut u32) as isize)),
    );
    let len = text.encode_utf16().count() as u32;
    assert_eq!((a, b), (len, len));
}

unsafe fn run() -> Result<()> {
    let tm: ITfThreadMgrEx = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
    let mut id = 0;
    tm.ActivateEx(&mut id, 0)?;
    let dll = LoadLibraryExW(w!("msftedit.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
    let host = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        w!("STATIC"),
        w!("Local test"),
        WS_CAPTION,
        40,
        40,
        560,
        104,
        None,
        None,
        None,
        None,
    )?;
    let field = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        w!("RICHEDIT50W"),
        w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        5,
        5,
        500,
        34,
        Some(host),
        Some(HMENU(301usize as _)),
        None,
        None,
    )?;
    edit::install(field, false).unwrap();
    let _ = ShowWindow(host, SW_SHOWNORMAL);
    let _ = SetFocus(Some(field));
    pump();
    let km: ITfKeystrokeMgr = tm.cast()?;
    eprintln!(
        "Keyboard {:?}, TSF focus {:?}, layout {:?}",
        km.GetForeground(),
        tm.IsThreadFocus(),
        GetKeyboardLayout(0)
    );
    if km.GetForeground() != Ok(FLOW) {
        // Limit activation to this disposable test process. No defaults,
        // layout list or user preferences are written.
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        let profile = GUID::from_u128(0x43f31f03_4f25_4bef_a9be_af79edcd7458);
        profiles.ActivateProfile(
            TF_PROFILETYPE_INPUTPROCESSOR,
            0x0404,
            &FLOW,
            &profile,
            HKL::default(),
            TF_IPPMF_FORPROCESS,
        )?;
        pump();
    }
    assert_eq!(km.GetForeground()?, FLOW);
    let flow = GetModuleHandleW(w!("Flow64.dll"))?;
    let mut name = [0u16; 1024];
    let len = GetModuleFileNameW(Some(flow), &mut name) as usize;
    let path = String::from_utf16_lossy(&name[..len]);
    eprintln!("Flow DLL {path}");
    assert!(path.eq_ignore_ascii_case(&std::env::var("SABLE_TEST_FLOW_DLL").unwrap()));
    let item = tm
        .cast::<ITfLangBarItemMgr>()?
        .GetItem(&GUID_LBI_INPUTMODE)?;
    assert_eq!(
        item.cast::<ITfLangBarItemButton>()?.GetText()?.to_string(),
        "EN"
    );
    let sink: ITfKeyEventSink = item.cast()?;
    let _ = SetFocus(Some(field));
    let doc = tm.GetFocus()?;
    tm.SetFocus(&doc)?;
    let ctx = doc.GetTop()?;
    sink.OnSetFocus(true)?;
    let pool: Vec<_> = index::providers().collect();
    for (input, expected) in [
        ("goo", "google.com"),
        ("bin", "bing.com"),
        ("fac", "facebook.com"),
        ("x", "x.com"),
        ("git", "git"),
        ("google.com", "google.com"),
        ("abc123", "abc123"),
    ] {
        SetWindowTextW(field, &HSTRING::new())?;
        pump();
        for (i, b) in input.bytes().enumerate() {
            let key = if b == b'.' {
                0xbe
            } else {
                b.to_ascii_uppercase() as u32
            };
            assert!(!press(&sink, &ctx, field, key, Some(b))?);
            expect_field(field, &input[..=i]);
        }
        if input != expected {
            let prefix = edit::submitted_text(field).unwrap();
            let hits = results(&pool, &prefix);
            assert_eq!(hits[0].display, expected);
            assert!(!press(&sink, &ctx, field, 9, None)?);
            let tail = index::suffix(&prefix, &hits[0]).unwrap();
            assert!(edit::append_completion(field, &prefix, tail));
        }
        assert!(!press(&sink, &ctx, field, 13, None)?);
        expect_field(field, expected);
        pump();
        expect_field(field, expected);
        println!("PASS {input} => {expected} before and after Enter");
    }
    // Prove the same released key really does trigger optional suggestions
    // on a regular RichEdit, using a different, unmarked field.
    let ordinary = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        w!("RICHEDIT50W"),
        w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        5,
        45,
        500,
        34,
        Some(host),
        Some(HMENU(302usize as _)),
        None,
        None,
    )?;
    edit::install(ordinary, true).unwrap();
    let _ = SetFocus(Some(ordinary));
    pump();
    let doc = tm.GetFocus()?;
    tm.SetFocus(&doc)?;
    let other = doc.GetTop()?;
    sink.OnSetFocus(true)?;
    for b in b"simlar" {
        assert!(!press(
            &sink,
            &other,
            ordinary,
            b.to_ascii_uppercase() as u32,
            Some(*b)
        )?);
    }
    expect_field(ordinary, "simlar");
    assert!(press(&sink, &other, ordinary, 9, None)?);
    expect_field(ordinary, "similar ");
    println!("PASS ordinary text simlar + Tab => similar with one space");
    sink.OnSetFocus(false)?;
    DestroyWindow(host)?;
    tm.Deactivate()?;
    FreeLibrary(dll)?;
    Ok(())
}

#[test]
#[ignore = "Requires an isolated Windows desktop, installed Flow in EN and default completion settings"]
fn installed_flow_english() -> Result<()> {
    assert_eq!(
        std::env::var("SABLE_FLOW_DESKTOP").as_deref(),
        Ok("isolated")
    );
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = run();
        CoUninitialize();
        result
    }
}
