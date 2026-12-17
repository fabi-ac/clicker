//! Handprobe für den Plattformadapter des laufenden Systems.
//!
//!   cargo run --example smoke -- info          Berechtigungen und Vordergrundfenster, ändert nichts
//!   cargo run --example smoke -- listen 10     zeigt 10 Sekunden lang Tasten und Maustasten
//!   cargo run --example smoke -- click 20      nach 3 Sekunden 20 Linksklicks mit 10 CPS
//!
//! `listen` und `click` brauchen unter macOS die Berechtigungen des Terminals und können
//! die Systemabfrage dazu auslösen. `click` klickt wirklich, an der Stelle des Mauszeigers.

use fabi_clicker_lib::platform::{self, ClickButton, HookEvent, InputEvent, Platform};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |default: u64| args.get(1).and_then(|v| v.parse().ok()).unwrap_or(default);
    let platform = match platform::native() {
        Ok(platform) => platform,
        Err(error) => {
            eprintln!("Kein Adapter: {}", error.0);
            std::process::exit(1);
        }
    };
    match args.first().map(String::as_str) {
        Some("info") => info(platform.as_ref()),
        Some("listen") => listen(platform.as_ref(), number(10)),
        Some("click") => click(platform.as_ref(), number(20)),
        _ => eprintln!("Aufruf: smoke info | listen [Sekunden] | click [Anzahl]"),
    }
}

fn info(platform: &dyn Platform) {
    println!("Berechtigungen: {:?}", platform.permissions());
    match platform.foreground() {
        Ok(Some(target)) => println!(
            "Vordergrund: {:?} (pid {}, app {:?}, handle {})",
            target.name, target.id.pid, target.id.app, target.id.handle
        ),
        Ok(None) => println!("Vordergrund: keiner"),
        Err(error) => println!("Vordergrund: Fehler {}", error.0),
    }
    let keymap = platform.keymap();
    println!("Esc: {:?} = {}", keymap.esc, (keymap.label)(keymap.esc));
    println!("Eigene pid: {}", std::process::id());
}

fn listen(platform: &dyn Platform, seconds: u64) {
    let keymap = platform.keymap();
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let hook = platform.start_input_hook(Box::new(move |event| {
        seen.fetch_add(1, Ordering::SeqCst);
        match event {
            HookEvent::Input(InputEvent::Down(t)) => println!("down {:?} {}", t, (keymap.label)(t)),
            HookEvent::Input(InputEvent::Up(t)) => println!("up   {:?} {}", t, (keymap.label)(t)),
            HookEvent::Lost => println!("Hook vom System abgeschaltet"),
        }
    }));
    let hook = match hook {
        Ok(hook) => hook,
        Err(error) => {
            eprintln!("Hook-Start fehlgeschlagen: {}", error.0);
            std::process::exit(1);
        }
    };
    println!("Hook läuft, {seconds} Sekunden.");
    std::thread::sleep(Duration::from_secs(seconds));
    drop(hook);
    println!("Hook beendet, {} Meldungen.", count.load(Ordering::SeqCst));
}

fn click(platform: &dyn Platform, clicks: u64) {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    // Der Hook läuft mit, um zu zeigen, dass die eigenen Klicks dort nicht ankommen.
    let hook = platform.start_input_hook(Box::new(move |event| {
        if matches!(event, HookEvent::Input(_)) {
            seen.fetch_add(1, Ordering::SeqCst);
        }
    }));
    if let Err(error) = &hook {
        println!("Ohne Hook-Gegenprobe: {}", error.0);
    }
    println!("In 3 Sekunden {clicks} Linksklicks mit 10 CPS. Maus und Tastatur nicht anfassen.");
    std::thread::sleep(Duration::from_secs(3));
    count.store(0, Ordering::SeqCst);
    platform.precise_timing(true);
    let start = Instant::now();
    let mut failed = 0;
    for k in 0..clicks {
        let due = start + Duration::from_millis(100 * k);
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        if platform.mouse_down(ClickButton::Left).is_err() {
            failed += 1;
        }
        std::thread::sleep(Duration::from_millis(25));
        if platform.mouse_up(ClickButton::Left).is_err() {
            failed += 1;
        }
    }
    let elapsed = start.elapsed();
    platform.precise_timing(false);
    std::thread::sleep(Duration::from_millis(300));
    println!("{clicks} Klicks in {elapsed:?}, fehlgeschlagene Aufrufe: {failed}");
    println!(
        "Eigene Klicks im Hook angekommen: {} (erwartet 0)",
        count.load(Ordering::SeqCst)
    );
    drop(hook);
}
