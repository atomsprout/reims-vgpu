//! Gamepads are opened, polled and closed only on SDL's UI thread, while a profile needs them.

use std::cell::RefCell;
use std::time::Instant;

use sdl3_sys::everything::*;

use crate::game_input::Profile;

/// SDL resources and the clock of the last poll, owned by the UI thread.
struct Pads {
    mapping: bool,
    initialized: bool,
    pad: *mut SDL_Gamepad,
    last: Instant,
}

thread_local! {
    static PADS: RefCell<Pads> = RefCell::new(Pads {
        mapping: false, initialized: false, pad: std::ptr::null_mut(), last: Instant::now(),
    });
}

/// Applies a profile's needs. Keyboard-only profiles never initialize gamepads.
pub(crate) fn profile(profile: Option<&Profile>) -> Result<(), String> {
    PADS.with(|p| {
        let mut p = p.borrow_mut();
        let needed = profile.is_some_and(Profile::gamepad);
        if needed && !p.initialized {
            // SAFETY: SDL's UI thread; paired with QuitSubSystem below.
            if !unsafe { SDL_InitSubSystem(SDL_INIT_GAMEPAD) } {
                return Err(format!("gamepad: {}", crate::sdl::sdl_error()));
            }
            p.initialized = true;
        } else if !needed && p.initialized {
            // SAFETY: the handle belongs to this UI thread.
            unsafe {
                if !p.pad.is_null() {
                    SDL_CloseGamepad(p.pad);
                }
                SDL_QuitSubSystem(SDL_INIT_GAMEPAD);
            }
            p.pad = std::ptr::null_mut();
            p.initialized = false;
        }
        p.mapping = profile.is_some();
        p.last = Instant::now();
        Ok(())
    })
}

/// Mapping needs a short UI tick; otherwise keep the original idle wait.
pub(crate) fn wait_ms(idle: i32) -> i32 {
    PADS.with(|p| if p.borrow().mapping { 16 } else { idle })
}

/// Sends digital edges before the next poll, preserving a down and up in one SDL batch.
pub(crate) fn event(kind: u32, event: &SDL_Event) -> bool {
    if kind != SDL_EVENT_GAMEPAD_BUTTON_DOWN.0 && kind != SDL_EVENT_GAMEPAD_BUTTON_UP.0 {
        return false;
    }
    // SAFETY: the discriminant names SDL_GamepadButtonEvent.
    let button = unsafe { event.gbutton };
    let ours = PADS.with(|p| {
        let p = p.borrow();
        // SAFETY: the UI thread's own handle, if a pad is open.
        !p.pad.is_null() && unsafe { SDL_GetGamepadID(p.pad) } == button.which
    });
    if ours {
        super::sdl::pad_edge(button.button, button.down);
    }
    true
}

/// Polls the first available pad. Removal closes it; the next poll opens a replacement.
/// Hot-plug enumeration is on the UI thread, after SDL has pumped its event queue.
pub(crate) fn tick() {
    let (axes, buttons, dt) = PADS.with(|p| {
        let mut p = p.borrow_mut();
        let now = Instant::now();
        let dt = now.duration_since(p.last).as_secs_f64();
        p.last = now;
        let mut axes = [(0.0, 0.0); 2];
        let mut buttons = [false; 15];
        if p.initialized {
            // SAFETY: SDL's UI thread and only handles opened here.
            unsafe {
                if !p.pad.is_null() && !SDL_GamepadConnected(p.pad) {
                    SDL_CloseGamepad(p.pad);
                    p.pad = std::ptr::null_mut();
                    // A replacement must first observe all controls released.
                } else if p.pad.is_null() {
                    let mut count = 0;
                    let ids = SDL_GetGamepads(&mut count);
                    if !ids.is_null() {
                        if count > 0 {
                            p.pad = SDL_OpenGamepad(*ids);
                        }
                        SDL_free(ids.cast());
                    }
                }
                if !p.pad.is_null() {
                    for (i, a) in axes.iter_mut().enumerate() {
                        let axis =
                            |n| f64::from(SDL_GetGamepadAxis(p.pad, SDL_GamepadAxis(n))) / 32768.0;
                        *a = (axis(i as i32 * 2), axis(i as i32 * 2 + 1));
                    }
                    for (i, b) in buttons.iter_mut().enumerate() {
                        *b = SDL_GetGamepadButton(p.pad, SDL_GamepadButton(i as i32));
                    }
                }
            }
        }
        (axes, buttons, dt)
    });
    super::sdl::game_tick(axes, buttons, dt);
}
