//! Windows-Adapter: Klicks über `SendInput`, Eingaben über Low-Level-Hooks mit
//! eigener Message Loop, Fokus über das Vordergrundfenster.

use super::{
    mouse_label, ClickButton, Dispatcher, HookEvent, InputEvent, InputHook, InputSink, Keymap,
    MouseButton, PermissionKind, Permissions, Platform, PlatformError, Target, TargetId, Trigger,
};
use std::mem::size_of;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, MOUSE_EVENT_FLAGS,
    VK_BACK, VK_CAPITAL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F24, VK_HOME, VK_INSERT,
    VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MBUTTON, VK_NEXT, VK_NUMPAD0,
    VK_NUMPAD9, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SPACE,
    VK_TAB, VK_UP, VK_XBUTTON1, VK_XBUTTON2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, WindowFromPoint, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_QUIT, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_USER, WM_XBUTTONDOWN, WM_XBUTTONUP, XBUTTON1,
    XBUTTON2,
};

/// Festwert in `dwExtraInfo` ("FABI"). Daran erkennen die Hooks die eigenen Klicks.
const EXTRA_INFO_MARK: usize = 0x4641_4249;

pub struct WindowsPlatform {
    /// Ob `timeBeginPeriod(1)` gerade aktiv ist. Jeder Aufruf braucht genau ein Gegenstück.
    precise: AtomicBool,
}

impl WindowsPlatform {
    pub fn new() -> Self {
        Self {
            precise: AtomicBool::new(false),
        }
    }
}

impl Default for WindowsPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WindowsPlatform {
    fn drop(&mut self) {
        self.precise_timing(false);
    }
}

impl Platform for WindowsPlatform {
    fn mouse_down(&self, button: ClickButton) -> Result<(), PlatformError> {
        send_mouse(match button {
            ClickButton::Left => MOUSEEVENTF_LEFTDOWN,
            ClickButton::Right => MOUSEEVENTF_RIGHTDOWN,
        })
    }

    fn mouse_up(&self, button: ClickButton) -> Result<(), PlatformError> {
        send_mouse(match button {
            ClickButton::Left => MOUSEEVENTF_LEFTUP,
            ClickButton::Right => MOUSEEVENTF_RIGHTUP,
        })
    }

    fn foreground(&self) -> Result<Option<Target>, PlatformError> {
        Ok(foreground_window())
    }

    fn permissions(&self) -> Permissions {
        Permissions::GRANTED
    }

    fn open_permission_settings(&self, _kind: PermissionKind) -> Result<(), PlatformError> {
        Err(PlatformError(
            "Unter Windows gibt es keine Berechtigung freizugeben".into(),
        ))
    }

    fn start_input_hook(&self, sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError> {
        let (dispatcher, tx) =
            Dispatcher::spawn(sink).map_err(|e| PlatformError(format!("Thread-Start: {e}")))?;
        let hooks = HookThread::start(tx)?;
        Ok(Box::new(WindowsHook {
            _hooks: hooks,
            _dispatcher: dispatcher,
        }))
    }

    fn keymap(&self) -> Keymap {
        Keymap {
            esc: Trigger::Key(VK_ESCAPE as u32),
            label,
        }
    }

    fn is_pressed(&self, trigger: Trigger) -> Option<bool> {
        let vk = match trigger {
            Trigger::Key(code) => i32::try_from(code).ok()?,
            // Links und rechts spiegeln auch die eigenen Klicks: keine verlässliche Auskunft.
            Trigger::Mouse(MouseButton::Left | MouseButton::Right) => return None,
            Trigger::Mouse(MouseButton::Middle) => i32::from(VK_MBUTTON),
            Trigger::Mouse(MouseButton::X1) => i32::from(VK_XBUTTON1),
            Trigger::Mouse(MouseButton::X2) => i32::from(VK_XBUTTON2),
        };
        // SAFETY: Abfrage ohne Zeiger. Das höchste Bit steht für „gerade gedrückt“.
        Some(unsafe { GetAsyncKeyState(vk) } < 0)
    }

    fn pointer_over_own_window(&self) -> bool {
        let mut point = POINT { x: 0, y: 0 };
        // SAFETY: `point` ist ein gültiger Ausgabepuffer.
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return false;
        }
        // SAFETY: Abfrage ohne Zeiger, das Ergebnis wird auf null geprüft.
        let hwnd = unsafe { WindowFromPoint(point) };
        if hwnd.is_null() {
            return false;
        }
        let mut pid = 0u32;
        // SAFETY: `hwnd` kommt gerade vom System, `pid` ist ein gültiger Ausgabepuffer.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        pid == std::process::id()
    }

    fn precise_timing(&self, on: bool) {
        if self.precise.swap(on, Ordering::SeqCst) == on {
            return;
        }
        // SAFETY: Aufrufe ohne Zeiger, jeder Beginn hat genau ein Ende.
        unsafe {
            if on {
                timeBeginPeriod(1);
            } else {
                timeEndPeriod(1);
            }
        }
    }
}

/// Reihenfolge der Felder ist die Reihenfolge beim Drop: erst die Hooks (geben den
/// Sender frei), dann der Dispatcher (wartet auf das Ende seines Threads).
struct WindowsHook {
    _hooks: HookThread,
    _dispatcher: Dispatcher,
}

impl InputHook for WindowsHook {}

// ---- Klicks ---------------------------------------------------------------------------------

fn send_mouse(flags: MOUSE_EVENT_FLAGS) -> Result<(), PlatformError> {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: EXTRA_INFO_MARK,
            },
        },
    };
    // SAFETY: `input` ist ein gültiger INPUT, die Größe stimmt.
    let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
    if sent == 1 {
        return Ok(());
    }
    // Windows sagt nicht, ob ein Fenster mit höheren Rechten den Klick abgelehnt hat (UIPI).
    // SAFETY: keine Vorbedingungen.
    let code = unsafe { GetLastError() };
    Err(PlatformError(format!(
        "SendInput wurde blockiert (Fehler {code}). Möglicherweise läuft das Ziel als Administrator."
    )))
}

// ---- Hooks ----------------------------------------------------------------------------------

/// Empfänger für die Hook-Prozeduren. Sie bekommen keinen eigenen Zeiger mit, deshalb
/// ein Static. Belegt heißt: Es läuft schon ein Hook.
static SINK: Mutex<Option<Sender<HookEvent>>> = Mutex::new(None);

fn set_sink(value: Option<Sender<HookEvent>>) {
    *SINK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = value;
}

fn emit(event: InputEvent) {
    // `try_lock`: Die Hook-Prozedur darf nie warten. Windows entfernt einen Hook, der zu
    // langsam antwortet, ohne Meldung. Ein verlorenes Event ist das kleinere Übel.
    if let Ok(guard) = SINK.try_lock() {
        if let Some(tx) = guard.as_ref() {
            let _ = tx.send(HookEvent::Input(event));
        }
    }
}

fn key_event(message: u32, vk: u32) -> Option<InputEvent> {
    match message {
        WM_KEYDOWN | WM_SYSKEYDOWN => Some(InputEvent::Down(Trigger::Key(vk))),
        WM_KEYUP | WM_SYSKEYUP => Some(InputEvent::Up(Trigger::Key(vk))),
        _ => None,
    }
}

fn mouse_event(message: u32, mouse_data: u32) -> Option<InputEvent> {
    let xbutton = || match ((mouse_data >> 16) & 0xFFFF) as u16 {
        XBUTTON1 => Some(MouseButton::X1),
        XBUTTON2 => Some(MouseButton::X2),
        _ => None,
    };
    let down = |b: MouseButton| InputEvent::Down(Trigger::Mouse(b));
    let up = |b: MouseButton| InputEvent::Up(Trigger::Mouse(b));
    match message {
        WM_LBUTTONDOWN => Some(down(MouseButton::Left)),
        WM_LBUTTONUP => Some(up(MouseButton::Left)),
        WM_RBUTTONDOWN => Some(down(MouseButton::Right)),
        WM_RBUTTONUP => Some(up(MouseButton::Right)),
        WM_MBUTTONDOWN => Some(down(MouseButton::Middle)),
        WM_MBUTTONUP => Some(up(MouseButton::Middle)),
        WM_XBUTTONDOWN => xbutton().map(down),
        WM_XBUTTONUP => xbutton().map(up),
        _ => None,
    }
}

fn handle_keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) {
    if code != HC_ACTION as i32 || lparam == 0 {
        return;
    }
    // SAFETY: Bei HC_ACTION zeigt `lparam` auf eine KBDLLHOOKSTRUCT.
    let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
    if info.flags & LLKHF_INJECTED != 0 || info.dwExtraInfo == EXTRA_INFO_MARK {
        return;
    }
    if let Some(event) = key_event(wparam as u32, info.vkCode) {
        emit(event);
    }
}

fn handle_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) {
    if code != HC_ACTION as i32 || lparam == 0 {
        return;
    }
    // SAFETY: Bei HC_ACTION zeigt `lparam` auf eine MSLLHOOKSTRUCT.
    let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
    if info.flags & LLMHF_INJECTED != 0 || info.dwExtraInfo == EXTRA_INFO_MARK {
        return;
    }
    if let Some(event) = mouse_event(wparam as u32, info.mouseData) {
        emit(event);
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Kein Panic über die FFI-Grenze.
    let _ = catch_unwind(AssertUnwindSafe(|| handle_keyboard(code, wparam, lparam)));
    // SAFETY: Die Argumente gehen unverändert weiter. Das erste wird ignoriert.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let _ = catch_unwind(AssertUnwindSafe(|| handle_mouse(code, wparam, lparam)));
    // SAFETY: Die Argumente gehen unverändert weiter. Das erste wird ignoriert.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

struct HookThread {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl HookThread {
    fn start(tx: Sender<HookEvent>) -> Result<HookThread, PlatformError> {
        {
            let mut sink = SINK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if sink.is_some() {
                return Err(PlatformError("Es läuft bereits ein Eingabe-Hook".into()));
            }
            *sink = Some(tx);
        }
        let (ready_tx, ready_rx) = channel::<Result<u32, PlatformError>>();
        let spawned = std::thread::Builder::new()
            .name("input-hooks".into())
            .spawn(move || hook_thread(ready_tx));
        let join = match spawned {
            Ok(join) => join,
            Err(e) => {
                set_sink(None);
                return Err(PlatformError(format!("Thread-Start: {e}")));
            }
        };
        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(HookThread {
                thread_id,
                join: Some(join),
            }),
            Ok(Err(error)) => {
                let _ = join.join();
                set_sink(None);
                Err(error)
            }
            Err(_) => {
                let _ = join.join();
                set_sink(None);
                Err(PlatformError("Hook-Thread vorzeitig beendet".into()))
            }
        }
    }
}

impl Drop for HookThread {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            // SAFETY: Aufruf ohne Zeiger.
            let posted = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
            // Ohne zugestellte Nachricht würde das Warten nie enden.
            if posted != 0 {
                let _ = join.join();
            }
        }
        set_sink(None);
    }
}

fn hook_thread(ready: Sender<Result<u32, PlatformError>>) {
    // SAFETY: MSG besteht nur aus Zahlen und Zeigern, alles null ist ein gültiger Wert.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    // Legt die Message Queue an, bevor jemand die Thread-ID für WM_QUIT benutzt.
    // SAFETY: `msg` ist gültig, PM_NOREMOVE entnimmt nichts.
    unsafe { PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE) };

    // Low-Level-Hooks gelten systemweit (Thread-ID 0) und laufen im eigenen Prozess.
    // SAFETY: Die Prozedur hat die geforderte Signatur und lebt so lange wie das Programm.
    let keyboard = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), null_mut(), 0) };
    if keyboard.is_null() {
        // SAFETY: keine Vorbedingungen.
        let code = unsafe { GetLastError() };
        let _ = ready.send(Err(PlatformError(format!(
            "Tastatur-Hook ließ sich nicht setzen (Fehler {code})"
        ))));
        return;
    }
    // SAFETY: wie oben.
    let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), null_mut(), 0) };
    if mouse.is_null() {
        // SAFETY: `keyboard` ist ein gültiger Hook dieses Threads.
        let code = unsafe {
            let code = GetLastError();
            UnhookWindowsHookEx(keyboard);
            code
        };
        let _ = ready.send(Err(PlatformError(format!(
            "Maus-Hook ließ sich nicht setzen (Fehler {code})"
        ))));
        return;
    }
    // SAFETY: keine Vorbedingungen.
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));

    // Ohne diese Schleife ruft Windows die Hooks nie auf. 0 heißt WM_QUIT, -1 Fehler.
    loop {
        // SAFETY: `msg` ist gültig.
        let result = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if result < 0 {
            // Die Schleife endet ohne Auftrag: Die Hooks liefern ab jetzt nichts mehr.
            let sink = SINK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(tx) = sink.as_ref() {
                let _ = tx.send(HookEvent::Lost);
            }
        }
        if result <= 0 {
            break;
        }
    }
    // SAFETY: Beide Hooks gehören diesem Thread.
    unsafe {
        UnhookWindowsHookEx(keyboard);
        UnhookWindowsHookEx(mouse);
    }
}

// ---- Fokus ----------------------------------------------------------------------------------

fn window_title(hwnd: HWND) -> String {
    // SAFETY: Ein ungültiges Fenster ergibt 0.
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; length as usize + 1];
    // SAFETY: Der Puffer fasst `length` Zeichen und das Endezeichen.
    let copied = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    if copied <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..copied as usize])
}

fn foreground_window() -> Option<Target> {
    // SAFETY: keine Vorbedingungen. Null heißt: kein Vordergrundfenster.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return None;
    }
    let mut pid: u32 = 0;
    // SAFETY: `pid` ist ein gültiger Zeiger.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if thread == 0 {
        return None;
    }
    // Den Titel eines eigenen Fensters liest Windows über eine Nachricht an dessen
    // Thread. Wartet der gerade auf uns, käme die Antwort nie. Gebraucht wird der Titel
    // dort ohnehin nicht: Das eigene Fenster ist nie Klickziel.
    let name = if pid == std::process::id() {
        String::new()
    } else {
        window_title(hwnd)
    };
    Some(Target {
        id: TargetId {
            handle: hwnd as usize as u64,
            pid,
            app: String::new(),
        },
        name,
    })
}

// ---- Tastennamen ----------------------------------------------------------------------------

fn label(trigger: Trigger) -> String {
    match trigger {
        Trigger::Key(code) => key_name(code),
        Trigger::Mouse(button) => mouse_label(button).to_string(),
    }
}

fn key_name(vk: u32) -> String {
    let fixed = match u16::try_from(vk).unwrap_or(0) {
        VK_SPACE => "Space",
        VK_TAB => "Tab",
        VK_ESCAPE => "Esc",
        VK_RETURN => "Enter",
        VK_BACK => "Backspace",
        VK_DELETE => "Delete",
        VK_INSERT => "Insert",
        VK_HOME => "Home",
        VK_END => "End",
        VK_PRIOR => "Page Up",
        VK_NEXT => "Page Down",
        VK_CAPITAL => "Caps Lock",
        VK_LSHIFT => "Left Shift",
        VK_RSHIFT => "Right Shift",
        VK_LCONTROL => "Left Ctrl",
        VK_RCONTROL => "Right Ctrl",
        VK_LMENU => "Left Alt",
        VK_RMENU => "Right Alt",
        VK_LWIN => "Left Win",
        VK_RWIN => "Right Win",
        VK_LEFT => "Left",
        VK_UP => "Up",
        VK_RIGHT => "Right",
        VK_DOWN => "Down",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_string();
    }
    let (f1, f24) = (u32::from(VK_F1), u32::from(VK_F24));
    let (num0, num9) = (u32::from(VK_NUMPAD0), u32::from(VK_NUMPAD9));
    match vk {
        // Ziffern und Buchstaben haben als Tastencode ihr ASCII-Zeichen.
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        v if (f1..=f24).contains(&v) => format!("F{}", v - f1 + 1),
        v if (num0..=num9).contains(&v) => format!("Num {}", v - num0),
        v => format!("Key {v}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_cover_letters_function_keys_and_fallback() {
        assert_eq!(key_name(0x46), "F");
        assert_eq!(key_name(0x37), "7");
        assert_eq!(key_name(u32::from(VK_ESCAPE)), "Esc");
        assert_eq!(key_name(u32::from(VK_F1) + 5), "F6");
        assert_eq!(key_name(u32::from(VK_NUMPAD0) + 3), "Num 3");
        assert_eq!(key_name(0xE8), "Key 232");
        assert_eq!(label(Trigger::Mouse(MouseButton::X1)), "Mouse 4");
    }

    #[test]
    fn keyboard_messages_map_to_down_and_up() {
        let f = Trigger::Key(0x46);
        assert_eq!(key_event(WM_KEYDOWN, 0x46), Some(InputEvent::Down(f)));
        assert_eq!(key_event(WM_SYSKEYDOWN, 0x46), Some(InputEvent::Down(f)));
        assert_eq!(key_event(WM_KEYUP, 0x46), Some(InputEvent::Up(f)));
        assert_eq!(key_event(WM_SYSKEYUP, 0x46), Some(InputEvent::Up(f)));
        assert_eq!(key_event(WM_USER, 0x46), None);
    }

    #[test]
    fn mouse_messages_map_including_extra_buttons() {
        let x1 = u32::from(XBUTTON1) << 16;
        let x2 = u32::from(XBUTTON2) << 16;
        assert_eq!(
            mouse_event(WM_LBUTTONDOWN, 0),
            Some(InputEvent::Down(Trigger::Mouse(MouseButton::Left)))
        );
        assert_eq!(
            mouse_event(WM_RBUTTONUP, 0),
            Some(InputEvent::Up(Trigger::Mouse(MouseButton::Right)))
        );
        assert_eq!(
            mouse_event(WM_XBUTTONDOWN, x1),
            Some(InputEvent::Down(Trigger::Mouse(MouseButton::X1)))
        );
        assert_eq!(
            mouse_event(WM_XBUTTONUP, x2),
            Some(InputEvent::Up(Trigger::Mouse(MouseButton::X2)))
        );
        assert_eq!(mouse_event(WM_XBUTTONDOWN, 0), None);
        assert_eq!(mouse_event(WM_USER, 0), None);
    }

    #[test]
    fn hook_starts_once_and_stops_cleanly() {
        let platform = WindowsPlatform::new();
        let hook = platform.start_input_hook(Box::new(|_| {})).unwrap();
        assert!(platform.start_input_hook(Box::new(|_| {})).is_err());
        drop(hook);
        let again = platform.start_input_hook(Box::new(|_| {})).unwrap();
        drop(again);
    }

    #[test]
    fn foreground_and_timing_do_not_fail() {
        let platform = WindowsPlatform::new();
        assert!(platform.foreground().is_ok());
        assert_eq!(platform.permissions(), Permissions::GRANTED);
        platform.precise_timing(true);
        platform.precise_timing(true);
        platform.precise_timing(false);
    }
}
