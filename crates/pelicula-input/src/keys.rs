// SPDX-License-Identifier: Apache-2.0
//! Taste: clasificarea simbolurilor (keysym, după tabelele publice X11), filtrul de confidențialitate și etichetele lizibile.
//! Totul aici este pur (fără X11), ca să poată fi testat.

/// Modificatorii ținuți apăsați în momentul unei taste.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_: bool,
}

impl Mods {
    /// Adevărat dacă e ținut un modificator care transformă tasta într-o comandă (Shift singur NU contează: Shift+a este tot text).
    pub fn is_command(self) -> bool {
        self.ctrl || self.alt || self.super_
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModKind {
    Ctrl,
    Alt,
    Shift,
    Super,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyClass {
    /// Shift, Ctrl, Alt, AltGr etc. — nu se notează niciodată singure.
    Modifier,
    /// Enter, Esc, săgeți, F1… — nu dezvăluie text.
    NonPrinting,
    /// Tot restul: litere, cifre, semne, spațiu, tastatura numerică, taste moarte, simboluri necunoscute.
    Printable,
}

/// Ce modificator „de comandă” reprezintă un keysym (dacă reprezintă unul).
pub fn modifier_of(ks: u32) -> Option<ModKind> {
    match ks {
        0xffe1 | 0xffe2 => Some(ModKind::Shift),
        0xffe3 | 0xffe4 => Some(ModKind::Ctrl),
        // Meta este tratat ca Alt.
        0xffe7..=0xffea => Some(ModKind::Alt),
        // Hyper este tratat ca Super.
        0xffeb..=0xffee => Some(ModKind::Super),
        _ => None,
    }
}

fn nonprinting_name(ks: u32) -> Option<String> {
    let s = match ks {
        0xff08 => "Backspace",
        0xff09 | 0xff89 | 0xfe20 => "Tab",
        0xff0a => "Linefeed",
        0xff0b => "Clear",
        0xff0d | 0xff8d => "Enter",
        0xff13 => "Pause",
        0xff14 => "ScrollLock",
        0xff15 => "SysRq",
        0xff1b => "Esc",
        0xffff => "Delete",
        0xff50 => "Home",
        0xff51 => "←",
        0xff52 => "↑",
        0xff53 => "→",
        0xff54 => "↓",
        0xff55 => "PgUp",
        0xff56 => "PgDn",
        0xff57 => "End",
        0xff58 => "Begin",
        0xff60 => "Select",
        0xff61 => "PrtSc",
        0xff62 => "Execute",
        0xff63 => "Insert",
        0xff65 => "Undo",
        0xff66 => "Redo",
        0xff67 => "Menu",
        0xff68 => "Find",
        0xff69 => "Cancel",
        0xff6a => "Help",
        0xff6b => "Break",
        0xff7f => "NumLock",
        0xffe5 => "CapsLock",
        0xff91..=0xff94 => return Some(format!("F{}", ks - 0xff91 + 1)),
        0xffbe..=0xffe0 => return Some(format!("F{}", ks - 0xffbe + 1)),
        0x1008ff11 => "Vol−",
        0x1008ff12 => "Mute",
        0x1008ff13 => "Vol+",
        0x1008ff14 => "Play",
        0x1008ff15 => "Stop",
        0x1008ff16 => "Prev",
        0x1008ff17 => "Next",
        // Restul tastelor multimedia / de funcție ale producătorilor (XF86…).
        0x1008fe00..=0x1008ffff => "Media",
        _ => return None,
    };
    Some(s.to_string())
}

/// Clasifică un singur keysym. Regula de siguranță: ce nu cunoaștem este considerat tipăribil (deci ascuns implicit).
pub fn classify_keysym(ks: u32) -> KeyClass {
    match ks {
        // Shift/Ctrl/Meta/Alt/Super/Hyper (fără CapsLock 0xffe5), ShiftLock, comutatoare de nivel/grup (AltGr = ISO_Level3_Shift), Mode_switch.
        0xffe1..=0xffe4 | 0xffe6..=0xffee | 0xfe01..=0xfe13 | 0xff7e => KeyClass::Modifier,
        _ if nonprinting_name(ks).is_some() => KeyClass::NonPrinting,
        _ => KeyClass::Printable,
    }
}

/// Clasifică o tastă după TOATE simbolurile ei (toate coloanele din tabela de taste, `0` = NoSymbol).
/// Dacă oricare coloană este tipăribilă, tasta este tratată ca tipăribilă: de exemplu tastatura numerică
/// (KP_Home pe coloana 0, KP_7 pe coloana 1) nu poate scăpa cifrele unui PIN prin filtrul implicit.
pub fn classify_keycode(syms: &[u32]) -> KeyClass {
    let mut real = syms.iter().copied().filter(|&k| k != 0);
    match real.next() {
        None => KeyClass::Printable,
        Some(first) if classify_keysym(first) == KeyClass::Modifier => KeyClass::Modifier,
        Some(first) => {
            if classify_keysym(first) == KeyClass::Printable || real.any(|k| classify_keysym(k) == KeyClass::Printable) {
                KeyClass::Printable
            } else {
                KeyClass::NonPrinting
            }
        }
    }
}

/// FILTRUL DE CONFIDENȚIALITATE. Hotărăște dacă o apăsare de tastă are voie să fie notată.
/// - modificatorii singuri: niciodată;
/// - tastele netipăribile: întotdeauna;
/// - tastele tipăribile: doar în combinație cu Ctrl/Alt/Super sau dacă `all_keys` a fost cerut explicit.
pub fn should_record(class: KeyClass, mods: Mods, all_keys: bool) -> bool {
    match class {
        KeyClass::Modifier => false,
        KeyClass::NonPrinting => true,
        KeyClass::Printable => all_keys || mods.is_command(),
    }
}

/// Caracterul unui keysym tipăribil, dacă îl putem afla.
pub fn keysym_char(ks: u32) -> Option<char> {
    match ks {
        0x20..=0x7e | 0xa0..=0xff => char::from_u32(ks),
        0x0100_0000..=0x0110_ffff => char::from_u32(ks - 0x0100_0000).filter(|c| !c.is_control()),
        // Câteva simboluri Latin-2 folosite de aranjamentele românești vechi.
        0x1c3 => Some('Ă'),
        0x1e3 => Some('ă'),
        0x1aa => Some('Ş'),
        0x1ba => Some('ş'),
        0x1de => Some('Ţ'),
        0x1fe => Some('ţ'),
        _ => None,
    }
}

fn printable_name(ks: u32, upper: bool) -> String {
    match ks {
        0x20 | 0xff80 => "Space".to_string(),
        0xffb0..=0xffb9 => format!("Num{}", ks - 0xffb0),
        0xffaa => "Num*".to_string(),
        0xffab => "Num+".to_string(),
        0xffac => "Num,".to_string(),
        0xffad => "Num-".to_string(),
        0xffae => "Num.".to_string(),
        0xffaf => "Num/".to_string(),
        0xffbd => "Num=".to_string(),
        0xff95..=0xff9f => "NumPad".to_string(),
        _ => match keysym_char(ks) {
            Some(c) if upper => c.to_uppercase().collect(),
            Some(c) => c.to_string(),
            None => "?".to_string(),
        },
    }
}

/// Eticheta lizibilă a unei apăsări. `base` este simbolul de pe coloana 0, `shifted` cel de pe coloana 1 (0 dacă lipsește).
/// Întoarce `None` pentru modificatori și pentru taste fără simbol. NU aplică filtrul — vezi [`should_record`].
pub fn key_label(base: u32, shifted: u32, mods: Mods) -> Option<String> {
    if base == 0 {
        return None;
    }
    let class = classify_keysym(base);
    if class == KeyClass::Modifier {
        return None;
    }
    let mut out = String::new();
    if mods.ctrl {
        out.push_str("Ctrl+");
    }
    if mods.alt {
        out.push_str("Alt+");
    }
    if class == KeyClass::NonPrinting {
        if mods.shift {
            out.push_str("Shift+");
        }
        if mods.super_ {
            out.push_str("Super+");
        }
        out.push_str(&nonprinting_name(base)?);
        return Some(out);
    }
    if mods.is_command() {
        // Combinație: „Ctrl+Shift+S”, cu litera tastei de bază, majusculă.
        if mods.shift {
            out.push_str("Shift+");
        }
        if mods.super_ {
            out.push_str("Super+");
        }
        out.push_str(&printable_name(base, true));
    } else if mods.shift && shifted != 0 && classify_keysym(shifted) == KeyClass::Printable {
        out.push_str(&printable_name(shifted, false));
    } else {
        out.push_str(&printable_name(base, mods.shift));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { ctrl: false, alt: false, shift: false, super_: false };
    const CTRL: Mods = Mods { ctrl: true, alt: false, shift: false, super_: false };
    const SHIFT: Mods = Mods { ctrl: false, alt: false, shift: true, super_: false };

    #[test]
    fn filtrul_ascunde_textul_simplu() {
        // litere, cifre, semne, spațiu, cu sau fără Shift: NU se notează implicit
        for ks in [0x61u32, 0x41, 0x31, 0x20, 0x2e, 0xe2, 0x1e3, 0x0100_0219, 0xffb7, 0xff97, 0xfe51, 0x12345] {
            let c = classify_keysym(ks);
            assert_eq!(c, KeyClass::Printable, "keysym {ks:#x}");
            assert!(!should_record(c, NONE, false), "keysym {ks:#x}");
            assert!(!should_record(c, SHIFT, false), "keysym {ks:#x}");
            assert!(should_record(c, NONE, true));
            assert!(should_record(c, CTRL, false));
            assert!(should_record(c, Mods { alt: true, ..NONE }, false));
            assert!(should_record(c, Mods { super_: true, ..NONE }, false));
        }
    }

    #[test]
    fn filtrul_lasa_tastele_netiparibile() {
        for ks in [0xff0du32, 0xff1b, 0xff09, 0xff08, 0xff51, 0xff54, 0xffbe, 0xffc9, 0xffff, 0xff8d, 0xfe20, 0xffe5] {
            let c = classify_keysym(ks);
            assert_eq!(c, KeyClass::NonPrinting, "keysym {ks:#x}");
            assert!(should_record(c, NONE, false));
        }
    }

    #[test]
    fn modificatorii_nu_se_noteaza_niciodata() {
        for ks in [0xffe1u32, 0xffe2, 0xffe3, 0xffe4, 0xffe9, 0xffea, 0xffeb, 0xffe7, 0xfe03, 0xff7e] {
            let c = classify_keysym(ks);
            assert_eq!(c, KeyClass::Modifier, "keysym {ks:#x}");
            assert!(!should_record(c, CTRL, true));
            assert_eq!(key_label(ks, 0, CTRL), None);
        }
    }

    #[test]
    fn altgr_nu_este_combinatie() {
        // AltGr (ISO_Level3_Shift) nu apare în Mods, deci AltGr+q = „â” rămâne text ascuns.
        assert_eq!(modifier_of(0xfe03), None);
        assert!(!should_record(KeyClass::Printable, NONE, false));
    }

    #[test]
    fn tasta_se_clasifica_dupa_toate_coloanele() {
        // tastatura numerică: KP_Home / KP_7
        assert_eq!(classify_keycode(&[0xff95, 0xffb7]), KeyClass::Printable);
        // o tastă netipăribilă pe grupul 1, dar literă pe grupul 2
        assert_eq!(classify_keycode(&[0xff1b, 0, 0x61, 0x41]), KeyClass::Printable);
        assert_eq!(classify_keycode(&[0xff09, 0xfe20]), KeyClass::NonPrinting);
        assert_eq!(classify_keycode(&[0xff0d, 0, 0xff0d]), KeyClass::NonPrinting);
        assert_eq!(classify_keycode(&[0xffe3, 0]), KeyClass::Modifier);
        assert_eq!(classify_keycode(&[0x73, 0x53]), KeyClass::Printable);
        // fără niciun simbol: necunoscut, deci ascuns
        assert_eq!(classify_keycode(&[0, 0]), KeyClass::Printable);
        assert_eq!(classify_keycode(&[]), KeyClass::Printable);
    }

    #[test]
    fn etichete() {
        assert_eq!(key_label(0x73, 0x53, CTRL).as_deref(), Some("Ctrl+S"));
        assert_eq!(key_label(0x73, 0x53, Mods { shift: true, ..CTRL }).as_deref(), Some("Ctrl+Shift+S"));
        assert_eq!(key_label(0xff0d, 0, NONE).as_deref(), Some("Enter"));
        assert_eq!(key_label(0xffc2, 0, NONE).as_deref(), Some("F5"));
        assert_eq!(key_label(0xffc9, 0, NONE).as_deref(), Some("F12"));
        assert_eq!(key_label(0xff1b, 0, NONE).as_deref(), Some("Esc"));
        assert_eq!(key_label(0xff09, 0xfe20, SHIFT).as_deref(), Some("Shift+Tab"));
        assert_eq!(key_label(0xffff, 0, Mods { ctrl: true, alt: true, ..NONE }).as_deref(), Some("Ctrl+Alt+Delete"));
        assert_eq!(key_label(0x6c, 0x4c, Mods { super_: true, ..NONE }).as_deref(), Some("Super+L"));
        assert_eq!(key_label(0xff51, 0, Mods { alt: true, ..NONE }).as_deref(), Some("Alt+←"));
        assert_eq!(key_label(0x20, 0, CTRL).as_deref(), Some("Ctrl+Space"));
        // text simplu (ajunge aici doar cu all_keys)
        assert_eq!(key_label(0x61, 0x41, NONE).as_deref(), Some("a"));
        assert_eq!(key_label(0x61, 0x41, SHIFT).as_deref(), Some("A"));
        assert_eq!(key_label(0x61, 0, SHIFT).as_deref(), Some("A"));
        assert_eq!(key_label(0x31, 0x21, SHIFT).as_deref(), Some("!"));
        assert_eq!(key_label(0x0100_0219, 0x0100_0218, NONE).as_deref(), Some("ș"));
        assert_eq!(key_label(0xffb7, 0, NONE).as_deref(), Some("Num7"));
        assert_eq!(key_label(0xfe51, 0, NONE).as_deref(), Some("?"));
        assert_eq!(key_label(0, 0, NONE), None);
    }

    #[test]
    fn felul_modificatorilor() {
        assert_eq!(modifier_of(0xffe3), Some(ModKind::Ctrl));
        assert_eq!(modifier_of(0xffe2), Some(ModKind::Shift));
        assert_eq!(modifier_of(0xffea), Some(ModKind::Alt));
        assert_eq!(modifier_of(0xffeb), Some(ModKind::Super));
        assert_eq!(modifier_of(0x61), None);
    }
}
