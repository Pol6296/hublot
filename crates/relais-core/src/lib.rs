//! Cœur de Relais : modèle de données, stockage, coffre de mots de passe,
//! lancement des connexions et outils réseau. Aucune dépendance à l'UI.

pub mod launch;
pub mod model;
pub mod secrets;
pub mod store;
pub mod tools;

pub use model::{Entry, Protocol, RdpOptions};
pub use store::{Database, Settings};
