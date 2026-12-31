//! Réglages d'une liaison série.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Parity {
    #[default]
    None,
    Odd,
    Even,
    Mark,
    Space,
}

impl Parity {
    pub const ALL: [Parity; 5] = [Parity::None, Parity::Odd, Parity::Even, Parity::Mark, Parity::Space];

    pub fn label(self) -> &'static str {
        match self {
            Parity::None => tr!("Aucune"),
            Parity::Odd => tr!("Impaire"),
            Parity::Even => tr!("Paire"),
            Parity::Mark => tr!("Marque"),
            Parity::Space => tr!("Espace"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopBits {
    #[default]
    One,
    OneAndHalf,
    Two,
}

impl StopBits {
    pub const ALL: [StopBits; 3] = [StopBits::One, StopBits::OneAndHalf, StopBits::Two];

    pub fn label(self) -> &'static str {
        match self {
            StopBits::One => "1",
            StopBits::OneAndHalf => tr!("1,5"),
            StopBits::Two => "2",
        }
    }
}

/// Contrôle de flux.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flow {
    #[default]
    None,
    /// Lignes RTS et CTS.
    Hardware,
    /// Caractères XON et XOFF.
    Software,
}

impl Flow {
    pub const ALL: [Flow; 3] = [Flow::None, Flow::Hardware, Flow::Software];

    pub fn label(self) -> &'static str {
        match self {
            Flow::None => tr!("Aucun"),
            Flow::Hardware => tr!("Matériel (RTS/CTS)"),
            Flow::Software => tr!("Logiciel (XON/XOFF)"),
        }
    }
}

/// Vitesses proposées ; toute autre valeur peut être saisie.
pub const SPEEDS: [u32; 9] = [1200, 2400, 4800, 9600, 19_200, 38_400, 57_600, 115_200, 230_400];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SerialOptions {
    pub baud: u32,
    /// 5 à 8.
    pub data_bits: u8,
    pub parity: Parity,
    pub stop_bits: StopBits,
    pub flow: Flow,
}

impl Default for SerialOptions {
    /// 9600 8N1, le réglage d'usine de la plupart des consoles de switchs.
    fn default() -> Self {
        Self { baud: 9600, data_bits: 8, parity: Parity::None, stop_bits: StopBits::One, flow: Flow::None }
    }
}

impl SerialOptions {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
