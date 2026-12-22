//! Cœur de Hublot : modèle de données, stockage, coffre chiffré,
//! lancement des connexions et outils réseau. Aucune dépendance à l'UI.

pub mod backup;
pub mod bench;
pub mod bitwarden;
pub mod external;
pub mod fuzzy;
pub mod icmp;
pub mod icons;
pub mod import;
pub mod launch;
pub mod migrate;
pub mod model;
pub mod multiping;
pub mod netscan;
pub mod pwcheck;
pub mod rdp_options;
pub mod rdpfile;
pub mod store;
pub mod tools;
pub mod vault;
pub mod wincred;

pub use external::ExtTool;
pub use model::{CredentialMode, Entry, EntryIcon, EntryStatus, OpenMode, Protocol, RdpOptions};
pub use store::{Database, FolderMeta, Settings, SshTerminal, ThemeChoice};
pub use vault::Vault;
