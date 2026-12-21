//! Cœur de Hublot : modèle de données, stockage, coffre chiffré,
//! lancement des connexions et outils réseau. Aucune dépendance à l'UI.

pub mod import;
pub mod launch;
pub mod model;
pub mod store;
pub mod tools;
pub mod vault;

pub use model::{Entry, Protocol, RdpOptions};
pub use store::{Database, Settings};
pub use vault::Vault;
