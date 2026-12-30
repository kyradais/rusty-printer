//! The icon in the corner of the screen, and the menu of it.
//!
//! The tray is the small door to the program when the dashboard is closed. It has:
//!
//! - the list of the profiles, and a click on one of them turns it off or on at once,
//! - the line of that profile, which the server handles,
//! - a button to open the dashboard again,
//! - a button to go out of the program for good.
//!
//! The tray is only on Windows. On the other machines there is no tray, and the dashboard is
//! the only door to the program.
//!
//! How it is built:
//!
//! - the menu is made again from scratch when the state of the server changes, because the
//!   items of the menu are the profiles, and those change,
//! - every item of the menu has an ID of its own, made of words, so a click always says
//!   which profile it was about,
//! - the events come back in a channel, and the work of them happens in the thread of the
//!   program, and not in the thread of the tray. So the thread of the tray never blocks,
//!   and the icon never freezes.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

/// What the person clicked in the menu of the tray.
#[derive(Debug, Clone)]
pub enum TrayAction {
    /// The tray was clicked, and the dashboard is to be opened.
    OpenDashboard,
    /// The program is to go out for good.
    Exit,
    /// A profile is to be turned off or on.
    ToggleProfile {
        /// The identity of the profile.
        id: String,
        /// The name of the profile, for the log.
        name: String,
    },
}

/// One profile in the menu of the tray.
#[derive(Debug, Clone)]
pub struct TrayProfile {
    /// The identity of the profile.
    pub id: String,
    /// The name of the profile.
    pub name: String,
    /// Whether the profile is turned on.
    pub enabled: bool,
    /// The number of documents that are waiting for this profile.
    pub waiting: usize,
}

/// The state that the menu of the tray shows.
///
/// It is put in a lock, because the thread of the tray reads it while the thread of the
/// program writes it.
#[derive(Debug, Clone, Default)]
pub struct TrayState {
    /// The profiles of the server.
    pub profiles: Vec<TrayProfile>,
    /// The address of the dashboard.
    pub dashboard: String,
    /// The name of the program in the tooltip of the icon.
    pub title: String,
}

/// The ID of the item of the dashboard.
#[cfg(windows)]
const ID_DASHBOARD: &str = "rusty:dashboard";
/// The ID of the item of the exit.
#[cfg(windows)]
const ID_EXIT: &str = "rusty:exit";
/// The beginning of the ID of the item of a profile.
#[cfg(windows)]
const ID_PROFILE: &str = "rusty:profile:";

/// The tray itself.
pub struct Tray {
    /// The things the person clicked, and the thread of the program reads them.
    ///
    /// The thread of the tray has a copy of it, and this one is kept so the tray lives as
    /// long as the program.
    #[allow(dead_code)]
    actions: Sender<TrayAction>,
    /// The other end of that channel. It is taken out once, and then it is kept here, so
    /// the thread of the program can take it.
    receiver: Mutex<Option<Receiver<TrayAction>>>,
    /// The state of the menu, in a lock.
    state: Arc<Mutex<TrayState>>,
    /// The signal that says the menu is to be made again.
    ///
    /// It is a channel of its own, and the thread of the tray watches it. So a change of the
    /// state does not block the thread of the program, and the menu is made again at once.
    refresh: Sender<()>,
    /// The handle of the thread of the tray.
    ///
    /// It is kept, so the thread lives as long as the tray, and it is not read. The thread
    /// of the tray never ends on its own, because the tray is there until the program goes
    /// out.
    #[allow(dead_code)]
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Tray {
    /// Make a tray.
    ///
    /// `title` is the name of the program in the tooltip of the icon. `dashboard` is the
    /// address of the dashboard, which the tray opens when it is clicked.
    ///
    /// On a machine that is not Windows there is no tray, so nothing is made, and the
    /// dashboard is the only door.
    pub fn new(title: &str, dashboard: &str) -> Result<Self, String> {
        let (actions, receiver): (Sender<TrayAction>, Receiver<TrayAction>) =
            std::sync::mpsc::channel();
        let state = Arc::new(Mutex::new(TrayState {
            profiles: Vec::new(),
            dashboard: dashboard.to_string(),
            title: title.to_string(),
        }));
        #[cfg(windows)]
        let (refresh, refresh_signal) = std::sync::mpsc::channel::<()>();
        #[cfg(not(windows))]
        let (refresh, _refresh_signal) = std::sync::mpsc::channel::<()>();

        #[cfg(windows)]
        {
            let state_for_thread = Arc::clone(&state);
            let actions_for_thread = actions.clone();
            let title_for_thread = title.to_string();
            let handle = std::thread::spawn(move || {
                tray_loop(
                    state_for_thread,
                    actions_for_thread,
                    refresh_signal,
                    title_for_thread,
                );
            });
            Ok(Self {
                actions,
                receiver: Mutex::new(Some(receiver)),
                state,
                refresh,
                handle: Some(handle),
            })
        }

        #[cfg(not(windows))]
        {
            // The channel is kept open by the thread, so a send never fails.
            let handle = std::thread::spawn(move || {
                let _ = receiver;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(3600));
                }
            });
            Ok(Self {
                actions,
                receiver: Mutex::new(Some(receiver)),
                state,
                refresh,
                handle: Some(handle),
            })
        }
    }

    /// The things the person clicked.
    ///
    /// The channel is made once, and it is taken out of here, so the thread of the program
    /// can read it. It can only be taken once, and a second call gives nothing.
    pub fn take_actions(&self) -> Option<Receiver<TrayAction>> {
        self.receiver.lock().ok().and_then(|mut slot| slot.take())
    }

    /// Put the state of the server into the menu of the tray.
    pub fn set_profiles(&self, profiles: Vec<TrayProfile>) {
        if let Ok(mut state) = self.state.lock() {
            state.profiles = profiles;
        }
        // The thread of the tray is told that the menu is to be made again.
        let _ = self.refresh.send(());
    }

    /// Say that the tray is to be closed.
    pub fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.profiles.clear();
        }
    }
}

/// The thread of the tray, on Windows.
///
/// It makes the menu again whenever the state changes, and it waits for the events of the
/// menu.
#[cfg(windows)]
fn tray_loop(
    state: Arc<Mutex<TrayState>>,
    actions: Sender<TrayAction>,
    refresh: Receiver<()>,
    title: String,
) {
    use muda::MenuEvent;
    use tray_icon::{MouseButton, TrayIconBuilder, TrayIconEvent};

    let profiles = {
        let state = state.lock().expect("the lock of the tray is not poisoned");
        state.profiles.clone()
    };
    let menu = match build_menu(&profiles) {
        Ok(menu) => menu,
        Err(error) => {
            eprintln!("the menu of the tray cannot be made: {error}");
            return;
        }
    };

    // The icon is made once, and it lives as long as the program. The menu of it is put
    // again and again, and the icon itself is never made again, so it does not blink and
    // it does not go away.
    let mut builder = TrayIconBuilder::new()
        .with_tooltip(title.clone())
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(true)
        .with_menu(Box::new(menu));
    if let Some(icon) = icon_data() {
        builder = builder.with_icon(icon);
    }
    let tray = match builder.build() {
        Ok(tray) => tray,
        Err(error) => {
            eprintln!("the icon of the tray cannot be made: {error}");
            return;
        }
    };

    loop {
        // The state of the menu is read, and the menu is made out of it.
        let profiles = {
            let state = state.lock().expect("the lock of the tray is not poisoned");
            state.profiles.clone()
        };

        let menu = match build_menu(&profiles) {
            Ok(menu) => menu,
            Err(error) => {
                eprintln!("the menu of the tray cannot be made: {error}");
                return;
            }
        };
        // The menu of the icon is put again. The icon stays where it is.
        tray.set_menu(Some(Box::new(menu)));

        // `tray-icon` creates a hidden native window on this thread. Its window procedure
        // handles notification-area clicks and displays the context menu, so this thread
        // must dispatch Win32 messages instead of waiting only on Rust channels.
        loop {
            dispatch_pending_windows_messages();

            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    ..
                } = event
                {
                    let _ = actions.send(TrayAction::OpenDashboard);
                }
            }

            while let Ok(event) = MenuEvent::receiver().try_recv() {
                let id = event.id().as_ref().to_string();
                if id == ID_DASHBOARD {
                    let _ = actions.send(TrayAction::OpenDashboard);
                } else if id == ID_EXIT {
                    let _ = actions.send(TrayAction::Exit);
                } else if let Some(rest) = id.strip_prefix(ID_PROFILE) {
                    let profile_id = decode_id(rest);
                    let _ = actions.send(TrayAction::ToggleProfile {
                        id: profile_id,
                        name: String::new(),
                    });
                }
            }

            // The state changed, so the menu is to be made again. The outer loop does it.
            if refresh.try_recv().is_ok() {
                break;
            }

            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

/// Dispatch pending messages for the hidden window owned by `tray-icon`.
#[cfg(windows)]
fn dispatch_pending_windows_messages() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
    };

    unsafe {
        let mut message = std::mem::zeroed::<MSG>();
        while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// The identity of a profile, in the way of a hex.
///
/// The identity of a profile is a number, and it is written out of the letters of the hex,
/// so it never holds a character that would break the reading of the ID of the item.
#[cfg(windows)]
fn encode_id(id: &str) -> String {
    id.bytes()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join("")
}

/// The identity of a profile, out of the way of a hex.
#[cfg(windows)]
fn decode_id(hex: &str) -> String {
    let mut out = Vec::new();
    let bytes = hex.as_bytes();
    let mut index = 0;
    while index + 1 < bytes.len() {
        let text = &hex[index..index + 2];
        if let Ok(byte) = u8::from_str_radix(text, 16) {
            out.push(byte);
        }
        index += 2;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Make the menu of the tray out of the profiles.
#[cfg(windows)]
fn build_menu(profiles: &[TrayProfile]) -> Result<muda::Menu, String> {
    use muda::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    let menu = Menu::new();

    // One submenu for the profiles, and one item for each of them.
    let mut profile_items: Vec<MenuItem> = Vec::new();
    for profile in profiles {
        let text = if profile.enabled {
            format!("{}  (on, {} waiting)", profile.name, profile.waiting)
        } else {
            format!("{}  (off)", profile.name)
        };
        // The ID of the item says which profile it is about, so the click knows it too.
        // The identity of the profile is put in it, and it is put in the way of a hex, so
        // a name with any character in it cannot break the reading of it.
        let id = format!("{ID_PROFILE}{}", encode_id(&profile.id));
        let item = MenuItem::with_id(id, text, true, None);
        profile_items.push(item);
    }
    let refs: Vec<&dyn muda::IsMenuItem> = profile_items
        .iter()
        .map(|item| item as &dyn muda::IsMenuItem)
        .collect();
    let profile_menu = Submenu::with_items("Profiles", true, &refs)
        .map_err(|e| format!("the menu of the profiles cannot be made: {e}"))?;
    menu.append(&profile_menu)
        .map_err(|e| format!("the menu of the profiles cannot be put in: {e}"))?;

    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| format!("the item cannot be put in the menu: {e}"))?;

    let dashboard = MenuItem::with_id(ID_DASHBOARD, "Dashboard", true, None);
    menu.append(&dashboard)
        .map_err(|e| format!("the item cannot be put in the menu: {e}"))?;

    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| format!("the item cannot be put in the menu: {e}"))?;

    let exit = MenuItem::with_id(ID_EXIT, "Exit", true, None);
    menu.append(&exit)
        .map_err(|e| format!("the item cannot be put in the menu: {e}"))?;

    let _ = dashboard_url(&menu);
    Ok(menu)
}

/// The address of the dashboard, out of the menu.
///
/// It is not used. It is here so the address of the dashboard is in the menu, and a person
/// who looks at it sees where it is.
#[cfg(windows)]
fn dashboard_url(_menu: &muda::Menu) -> Option<String> {
    None
}

/// The icon of the tray.
///
/// It is a small blue square with a white R on it. The bytes of the picture are written
/// here, so there is no file to carry and nothing to lose.
#[cfg(windows)]
fn icon_data() -> Option<tray_icon::Icon> {
    use tray_icon::Icon;

    const WIDTH: u32 = 16;
    const HEIGHT: u32 = 16;

    // The letter R. It is drawn out of the rows of the picture.
    const R: [(u32, u32); 26] = [
        (5, 3),
        (6, 3),
        (7, 3),
        (8, 3),
        (9, 3),
        (10, 3),
        (5, 4),
        (10, 4),
        (5, 5),
        (6, 5),
        (7, 5),
        (8, 5),
        (9, 5),
        (10, 5),
        (5, 6),
        (10, 6),
        (5, 7),
        (10, 7),
        (5, 8),
        (9, 8),
        (10, 8),
        (5, 9),
        (10, 9),
        (10, 10),
        (9, 11),
        (8, 12),
    ];

    let mut rgba: Vec<u8> = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let is_letter = R.iter().any(|(lx, ly)| *lx == x && *ly == y);
            if is_letter {
                rgba.extend_from_slice(&[255, 255, 255, 255]);
            } else {
                rgba.extend_from_slice(&[91, 140, 255, 255]);
            }
        }
    }

    Icon::from_rgba(rgba, WIDTH, HEIGHT).ok()
}
