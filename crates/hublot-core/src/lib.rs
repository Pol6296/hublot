//! Cœur de Hublot : modèle de données, stockage, coffre chiffré,
//! lancement des connexions et outils réseau. Aucune dépendance à l'UI.

// En premier : ses macros servent dans tous les autres modules.
#[macro_use]
pub mod lang;
pub mod accord;
pub mod applog;
pub mod backup;
pub mod bench;
pub mod bitwarden;
pub mod bulk;
pub mod client;
pub mod copies;
pub mod diag;
pub mod external;
pub mod fuzzy;
pub mod hello;
pub mod hyper;
pub mod icmp;
pub mod icons;
pub mod import;
pub mod inventory;
pub mod journal;
#[cfg(test)]
mod lang_tests;
pub mod launch;
pub mod live;
pub mod migrate;
pub mod model;
pub mod multiping;
pub mod netprofile;
pub mod netscan;
pub mod openvpn;
pub mod overview;
pub mod pwcheck;
pub mod pwreport;
pub mod query;
pub mod rdm;
pub mod rdp_options;
pub mod rdpfile;
pub mod redfish;
pub mod regroup;
pub mod removal;
pub mod restore;
pub mod scandiff;
pub mod sealed;
pub mod serial;
pub mod session_end;
pub mod shared;
pub mod ssh;
pub mod store;
pub mod telnet;
pub mod tools;
pub mod trace;
pub mod tree;
pub mod tunnel;
pub mod update;
pub mod vault;
pub mod veeam;
pub mod visits;
pub mod vitals;
pub mod vnc;
pub mod vpn;
pub mod wincred;

pub use model::{Browser, CredentialMode, Entry, EntryIcon, EntryStatus, OpenMode, Protocol, RdpOptions, SerialOptions, WebKind};
pub use shared::{Credential, FolderDefaults};
pub use store::{
    Database, FolderMeta, LaunchGroup, PerfSettings, PingTemplate, Reopen, SavedCommand, ScanTemplate, Settings, SidebarStyle, SshTerminal,
    ThemeChoice,
};
pub use tree::{Item, Spot};
pub use vault::Vault;
