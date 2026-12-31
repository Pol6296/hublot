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

    /// Écriture habituelle : `9600 8N1`.
    pub fn summary(&self) -> String {
        let parity = match self.parity {
            Parity::None => 'N',
            Parity::Odd => 'O',
            Parity::Even => 'E',
            Parity::Mark => 'M',
            Parity::Space => 'S',
        };
        let stop = match self.stop_bits {
            StopBits::One => "1",
            StopBits::OneAndHalf => "1.5",
            StopBits::Two => "2",
        };
        format!("{} {}{parity}{stop}", self.baud, self.data_bits)
    }
}

/// Nom de port tel que Windows l'écrit : `COM` et un nombre. Tout autre texte désignerait un fichier.
pub fn port_name(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_uppercase();
    let digits = text.strip_prefix("COM")?;
    let number = digits.parse::<u16>().ok().filter(|n| (1..=256).contains(n) && digits.bytes().all(|b| b.is_ascii_digit()))?;
    Some(format!("COM{number}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_de_port_strict() {
        assert_eq!(port_name(" com3 ").as_deref(), Some("COM3"));
        assert_eq!(port_name("COM012").as_deref(), Some("COM12"));
        for bad in ["", "COM", "COM0", "COM300", "COM+3", "COM3:", "LPT1", "COM3\\..\\x", "\\\\.\\COM3", "/dev/ttyS0", "COM٣"] {
            assert_eq!(port_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn reglages_en_un_mot() {
        let mut o = SerialOptions::default();
        assert_eq!(o.summary(), "9600 8N1");
        (o.baud, o.data_bits, o.parity, o.stop_bits) = (115_200, 7, Parity::Even, StopBits::Two);
        assert_eq!(o.summary(), "115200 7E2");
    }
}
