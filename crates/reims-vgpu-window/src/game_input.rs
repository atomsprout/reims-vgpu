//! Pure game input: profile parsing, held controls and four shared contacts.

use std::collections::BTreeSet;

/// A profile's physical control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Control {
    Key(u16),
    Button(u8),
}

/// One binding, in percentages of the shown picture; radius is of its width.
#[derive(Clone, Debug)]
enum Binding {
    Tap(Control, f64, f64),
    Keys([Control; 4], f64, f64, f64),
    Stick(bool, bool, f64, f64, f64),
}

/// A checked profile, independent of SDL.
#[derive(Clone, Debug, Default)]
pub(crate) struct Profile(Vec<Binding>);

/// A physical key name's USB keyboard usage, independent of the host layout.
fn key(name: &str) -> Option<u16> {
    let b = name.as_bytes();
    if b.len() == 1 {
        return match b[0] {
            b'a'..=b'z' => Some(u16::from(b[0] - b'a') + 4),
            b'1'..=b'9' => Some(u16::from(b[0] - b'1') + 30),
            b'0' => Some(39),
            _ => None,
        };
    }
    Some(match name {
        "enter" => 40,
        "escape" => 41,
        "backspace" => 42,
        "tab" => 43,
        "space" => 44,
        "minus" => 45,
        "equals" => 46,
        "leftbracket" => 47,
        "rightbracket" => 48,
        "backslash" => 49,
        "semicolon" => 51,
        "apostrophe" => 52,
        "grave" => 53,
        "comma" => 54,
        "period" => 55,
        "slash" => 56,
        "right" => 79,
        "left" => 80,
        "down" => 81,
        "up" => 82,
        "lctrl" => 224,
        "lshift" => 225,
        "lalt" => 226,
        "rctrl" => 228,
        "rshift" => 229,
        "ralt" => 230,
        _ => {
            return name
                .strip_prefix('f')
                .and_then(|n| n.parse::<u16>().ok())
                .filter(|n| (1..=12).contains(n))
                .map(|n| 57 + n);
        }
    })
}

/// SDL's standard gamepad button order, expressed without an SDL dependency.
fn control(name: &str) -> Result<Control, String> {
    if let Some(name) = name.strip_prefix("pad:") {
        let names = [
            "a",
            "b",
            "x",
            "y",
            "back",
            "guide",
            "start",
            "leftstick",
            "rightstick",
            "leftshoulder",
            "rightshoulder",
            "up",
            "down",
            "left",
            "right",
        ];
        return names
            .iter()
            .position(|n| *n == name)
            .map(|i| Control::Button(i as u8))
            .ok_or_else(|| format!("unknown gamepad button {name:?}"));
    }
    key(name)
        .map(Control::Key)
        .ok_or_else(|| format!("unknown key {name:?}"))
}

impl Profile {
    /// Parses one binding per line, with whitespace and trailing `#` comments.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let mut bindings = Vec::new();
        let mut used = BTreeSet::new();
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for (line, text) in text.lines().enumerate() {
            let words: Vec<_> = text
                .split('#')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            if words.is_empty() {
                continue;
            }
            let parse = || -> Result<Binding, String> {
                let number = |s: &str| {
                    s.parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite() && (0.0..=100.0).contains(n))
                        .ok_or_else(|| format!("{s:?} is not a percentage in 0..100"))
                };
                let circle = |x: &str, y: &str, r: &str| -> Result<_, String> {
                    let (x, y, r) = (number(x)?, number(y)?, number(r)?);
                    if r == 0.0 {
                        return Err("radius must be positive".into());
                    }
                    Ok((x, y, r))
                };
                match words.as_slice() {
                    ["tap", c, x, y] => Ok(Binding::Tap(control(c)?, number(x)?, number(y)?)),
                    ["stick", u, l, d, r, x, y, radius] => {
                        let cs = [control(u)?, control(l)?, control(d)?, control(r)?];
                        if cs.iter().any(|c| !matches!(c, Control::Key(_))) { return Err("four-key stick needs keyboard keys".into()); }
                        let (x, y, radius) = circle(x, y, radius)?;
                        Ok(Binding::Keys(cs, x, y, radius))
                    }
                    [verb @ ("stick" | "drag"), side @ ("pad:left" | "pad:right"), x, y, radius] => {
                        let (x, y, radius) = circle(x, y, radius)?;
                        Ok(Binding::Stick(*side == "pad:right", *verb == "drag", x, y, radius))
                    }
                    _ => Err("expected tap <control> x y, stick up left down right x y radius, or stick/drag pad:left|pad:right x y radius".into()),
                }
            };
            let binding = parse().map_err(|e| format!("line {}: {e}", line + 1))?;
            let controls = match &binding {
                Binding::Tap(c, ..) => vec![format!("{c:?}")],
                Binding::Keys(cs, ..) => cs.iter().map(|c| format!("{c:?}")).collect(),
                Binding::Stick(right, ..) => vec![format!("axis {right}")],
            };
            for c in controls {
                if !used.insert(c) {
                    return Err(format!("line {}: control used twice", line + 1));
                }
            }
            bindings.push(binding);
        }
        Ok(Self(bindings))
    }

    /// Number of bindings, including a stick as one.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether SDL's gamepad subsystem is needed.
    pub(crate) fn gamepad(&self) -> bool {
        self.0
            .iter()
            .any(|b| matches!(b, Binding::Tap(Control::Button(_), ..) | Binding::Stick(..)))
    }

    /// Whether a key is consumed while this profile is on.
    pub(crate) fn maps(&self, usage: u16) -> bool {
        let c = Control::Key(usage);
        self.0.iter().any(|b| match b {
            Binding::Tap(k, ..) => *k == c,
            Binding::Keys(ks, ..) => ks.contains(&c),
            Binding::Stick(..) => false,
        })
    }
}

/// An owner keeps its slot until lifted; new contacts take the lowest free slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Binding(usize),
    Pinch,
    Touch(u64, u64),
}

/// A contact's coordinates in percentages of the shown picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Contact {
    pub(crate) slot: u8,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) down: bool,
}

/// Mapping state and contact allocation, with no platform calls.
#[derive(Debug, Default)]
pub(crate) struct GameInput {
    pub(crate) profile: Option<Profile>,
    held: BTreeSet<Control>,
    slots: [Option<(Owner, f64, f64)>; 4],
    /// The plain mouse reserves slot zero while its left button is down.
    pub(crate) mouse_down: bool,
}

impl GameInput {
    /// Clears held controls and lifts all contacts before losing focus or changing profile.
    pub(crate) fn reset(&mut self) -> Vec<Contact> {
        self.held.clear();
        self.mouse_down = false;
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(i, s)| {
                s.take().map(|(_, x, y)| Contact {
                    slot: i as u8,
                    x,
                    y,
                    down: false,
                })
            })
            .collect()
    }

    /// Changes a key or button's held state. Repeated downs are harmless.
    pub(crate) fn held(&mut self, c: Control, down: bool) -> bool {
        if down {
            self.held.insert(c)
        } else {
            self.held.remove(&c)
        }
    }

    /// A real contact owns slot zero; a mouse press must wait for its lift.
    pub(crate) fn touch_at_zero(&self) -> bool {
        self.slots[0].is_some()
    }

    /// Whether this owner has a live contact; motion alone cannot create a real touch.
    pub(crate) fn owns(&self, owner: Owner) -> bool {
        self.slots.iter().flatten().any(|s| s.0 == owner)
    }

    /// Moves or lifts an owner's contact. With no free slot a new contact is ignored.
    pub(crate) fn contact(&mut self, owner: Owner, point: Option<(f64, f64)>) -> Vec<Contact> {
        let existing = self
            .slots
            .iter()
            .position(|s| s.is_some_and(|s| s.0 == owner));
        let first = if matches!(owner, Owner::Touch(..)) && !self.mouse_down {
            0
        } else {
            1
        };
        let Some(i) =
            existing.or_else(|| point.and_then(|_| (first..4).find(|&i| self.slots[i].is_none())))
        else {
            return Vec::new();
        };
        let old = self.slots[i];
        match point {
            Some((x, y)) => {
                let (x, y) = (x.clamp(0.0, 100.0), y.clamp(0.0, 100.0));
                self.slots[i] = Some((owner, x, y));
                if old == self.slots[i] {
                    return Vec::new();
                }
                vec![Contact {
                    slot: i as u8,
                    x,
                    y,
                    down: true,
                }]
            }
            None => {
                self.slots[i] = None;
                let (_, x, y) = old.unwrap();
                vec![Contact {
                    slot: i as u8,
                    x,
                    y,
                    down: false,
                }]
            }
        }
    }

    /// Updates bindings. Axes are -1..1, y down. `dt` is seconds since the last UI tick.
    /// Drag speed is one radius per second at full deflection and re-centres at the radius.
    pub(crate) fn update(&mut self, axes: [(f64, f64); 2], aspect: f64, dt: f64) -> Vec<Contact> {
        let mut out = Vec::new();
        let Some(profile) = self.profile.clone() else {
            return out;
        };
        for (i, b) in profile.0.iter().enumerate() {
            let owner = Owner::Binding(i);
            let point = match b {
                Binding::Tap(c, x, y) => self.held.contains(c).then_some((*x, *y)),
                Binding::Keys(cs, x, y, r) => {
                    let has = |i| if self.held.contains(&cs[i]) { 1.0 } else { 0.0 };
                    let (dx, dy): (f64, f64) = (has(3) - has(1), has(2) - has(0));
                    let length = dx.hypot(dy);
                    (length > 0.0).then(|| (x + dx / length * r, y + dy / length * r * aspect))
                }
                Binding::Stick(right, drag, x, y, r) => {
                    let (dx, dy) = axes[usize::from(*right)];
                    let length = dx.hypot(dy).min(1.0);
                    if length <= 0.2 {
                        None
                    } else {
                        let scale = (length - 0.2) / 0.8 / dx.hypot(dy);
                        let (dx, dy) = (dx * scale, dy * scale);
                        if *drag {
                            let old = self.slots.iter().flatten().find(|s| s.0 == owner);
                            let Some((_, px, py)) = old.copied() else {
                                out.extend(self.contact(owner, Some((*x, *y))));
                                continue;
                            };
                            let (nx, ny) = (
                                px + dx * r * dt.min(0.05),
                                py + dy * r * aspect * dt.min(0.05),
                            );
                            if ((nx - x).hypot((ny - y) / aspect)) >= *r
                                || !(0.0..=100.0).contains(&nx)
                                || !(0.0..=100.0).contains(&ny)
                            {
                                out.extend(self.contact(owner, None));
                                Some((*x, *y))
                            } else {
                                Some((nx, ny))
                            }
                        } else {
                            Some((x + dx * r, y + dy * r * aspect))
                        }
                    }
                }
            };
            out.extend(self.contact(owner, point));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bad numbers, unknown controls, duplicate controls and wrong arity are refused.
    #[test]
    fn profiles_are_checked() {
        for bad in [
            "tap space NaN 0",
            "tap space 101 0",
            "tap nope 1 2",
            "drag pad:a 0 0 3",
            "stick w a s d 10 10 0",
            "tap space 1 2\ntap space 3 4",
            "tap space 1",
        ] {
            assert!(Profile::parse(bad).is_err(), "{bad}");
        }
        let p = Profile::parse(
            "# profile\ntap space 85 80 # hold\nstick w a s d 18 75 10\ndrag pad:right 60 50 25",
        )
        .unwrap();
        assert_eq!(p.len(), 3);
        assert!(p.maps(44) && p.maps(26) && !p.maps(5) && p.gamepad());
    }

    /// Diagonals stay on the circle, opposing directions cancel, and reset lifts contacts.
    #[test]
    fn sticks_and_reset() {
        let mut g = GameInput {
            profile: Some(Profile::parse("stick w a s d 50 50 10").unwrap()),
            ..GameInput::default()
        };
        g.held(Control::Key(26), true);
        g.held(Control::Key(7), true);
        let c = g.update([(0.0, 0.0); 2], 2.0, 0.016)[0];
        assert!((c.x - 57.0710678).abs() < 0.0001);
        assert!((c.y - 35.8578644).abs() < 0.0001);
        assert!(!g.reset()[0].down);
        assert!(g.update([(0.0, 0.0); 2], 2.0, 0.016).is_empty());
    }

    /// Contacts keep their slots, saturation ignores new owners, and release makes room.
    #[test]
    fn allocation_and_dead_zone() {
        let mut g = GameInput::default();
        for i in 0..3 {
            assert_eq!(
                g.contact(Owner::Binding(i), Some((10.0, 20.0)))[0].slot,
                i as u8 + 1
            );
        }
        assert!(g.contact(Owner::Pinch, Some((50.0, 50.0))).is_empty());
        g.contact(Owner::Binding(1), None);
        assert_eq!(g.contact(Owner::Pinch, Some((50.0, 50.0)))[0].slot, 2);
        g.reset();
        g.profile = Some(Profile::parse("stick pad:left 50 50 10").unwrap());
        assert!(g.update([(0.1, 0.1), (0.0, 0.0)], 1.0, 0.016).is_empty());
        assert!(g.update([(1.0, 0.0), (0.0, 0.0)], 1.0, 0.016)[0].down);
        assert!(!g.update([(0.0, 0.0); 2], 1.0, 0.016)[0].down);
    }

    /// Camera look begins at its centre and lifts before beginning a new drag at its limit.
    #[test]
    fn camera_drag_recentres_and_releases() {
        let mut g = GameInput {
            profile: Some(Profile::parse("drag pad:right 50 50 10").unwrap()),
            ..GameInput::default()
        };
        let axes = [(0.0, 0.0), (1.0, 0.0)];
        let start = g.update(axes, 1.0, 0.05);
        assert_eq!((start[0].x, start[0].y), (50.0, 50.0));
        let mut recentered = false;
        for _ in 0..25 {
            let events = g.update(axes, 1.0, 0.05);
            if events.len() == 2 {
                assert!(!events[0].down && events[1].down);
                assert_eq!((events[1].x, events[1].y), (50.0, 50.0));
                recentered = true;
            }
        }
        assert!(recentered);
        assert!(!g.update([(0.0, 0.0); 2], 1.0, 0.016)[0].down);
    }

    /// Mouse slot zero is reserved; opposite directions cancel to a lifted stick.
    #[test]
    fn mouse_reservation_and_opposing_keys() {
        let mut g = GameInput::default();
        g.mouse_down = true;
        assert_eq!(g.contact(Owner::Touch(1, 1), Some((50.0, 50.0)))[0].slot, 1);
        g.reset();
        assert_eq!(g.contact(Owner::Touch(1, 1), Some((50.0, 50.0)))[0].slot, 0);
        g.reset();
        g.profile = Some(Profile::parse("stick w a s d 50 50 10").unwrap());
        g.held(Control::Key(26), true);
        assert!(g.update([(0.0, 0.0); 2], 1.0, 0.0)[0].down);
        g.held(Control::Key(22), true);
        assert!(!g.update([(0.0, 0.0); 2], 1.0, 0.0)[0].down);
    }
}
