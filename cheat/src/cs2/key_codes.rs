use egui::{Key, Modifiers, PointerButton};
use serde::{Deserialize, Serialize};
use strum::EnumIter;

// https://gitlab.com/KittenPopo/csgo-2018-source/-/blob/main/public/inputsystem/ButtonCode.h
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, EnumIter, Serialize, Deserialize)]
pub enum KeyCode {
    None = 0,
    Num0 = 1,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Space = 66,
    Backspace,
    Tab,
    Escape = 71,
    Insert = 73,
    Delete,
    Home,
    End,
    LeftShift = 80,
    LeftAlt = 82,
    LeftControl = 84,
    MouseLeft = 317,
    MouseRight,
    MouseMiddle,
    Mouse4,
    Mouse5,
    MouseWheelUp,
    MouseWheelDown,
}

impl KeyCode {
    pub fn from_egui(key: Key) -> Option<Self> {
        Some(match key {
            Key::Num0 => Self::Num0,
            Key::Num1 => Self::Num1,
            Key::Num2 => Self::Num2,
            Key::Num3 => Self::Num3,
            Key::Num4 => Self::Num4,
            Key::Num5 => Self::Num5,
            Key::Num6 => Self::Num6,
            Key::Num7 => Self::Num7,
            Key::Num8 => Self::Num8,
            Key::Num9 => Self::Num9,
            Key::A => Self::A,
            Key::B => Self::B,
            Key::C => Self::C,
            Key::D => Self::D,
            Key::E => Self::E,
            Key::F => Self::F,
            Key::G => Self::G,
            Key::H => Self::H,
            Key::I => Self::I,
            Key::J => Self::J,
            Key::K => Self::K,
            Key::L => Self::L,
            Key::M => Self::M,
            Key::N => Self::N,
            Key::O => Self::O,
            Key::P => Self::P,
            Key::Q => Self::Q,
            Key::R => Self::R,
            Key::S => Self::S,
            Key::T => Self::T,
            Key::U => Self::U,
            Key::V => Self::V,
            Key::W => Self::W,
            Key::X => Self::X,
            Key::Y => Self::Y,
            Key::Z => Self::Z,
            Key::Space => Self::Space,
            Key::Backspace => Self::Backspace,
            Key::Tab => Self::Tab,
            Key::Escape => Self::Escape,
            Key::Insert => Self::Insert,
            Key::Delete => Self::Delete,
            Key::Home => Self::Home,
            Key::End => Self::End,
            _ => return None,
        })
    }

    pub fn from_egui_modifiers(modifiers: Modifiers) -> Option<Self> {
        Some(match modifiers {
            Modifiers::CTRL => Self::LeftControl,
            Modifiers::SHIFT => Self::LeftShift,
            Modifiers::ALT => Self::LeftAlt,
            _ => return None,
        })
    }

    pub fn from_egui_mouse(button: PointerButton) -> Self {
        match button {
            PointerButton::Primary => Self::MouseLeft,
            PointerButton::Secondary => Self::MouseRight,
            PointerButton::Middle => Self::MouseMiddle,
            PointerButton::Extra1 => Self::Mouse4,
            PointerButton::Extra2 => Self::Mouse5,
        }
    }

    pub fn usize(self) -> usize {
        self as usize
    }
}
