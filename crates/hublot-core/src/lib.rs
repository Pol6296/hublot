//! Cœur de Hublot : modèle de données, stockage, coffre chiffré,
//! lancement des connexions et outils réseau. Aucune dépendance à l'UI.

pub mod bench;
pub mod external;
pub mod fuzzy;
pub mod import;
pub mod launch;
pub mod model;
pub mod store;
pub mod tools;
pub mod vault;

pub use external::ExtTool;
pub use model::{Entry, Protocol, RdpOptions};
pub use store::{Database, Settings, ThemeChoice};
pub use vault::Vault;
