//! Page d'un client : qui appeler, quel contrat, quelles consignes. Rangée avec le dossier du client.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contact {
    pub name: String,
    /// « Responsable informatique », « Accueil ».
    pub role: String,
    pub phone: String,
    pub email: String,
}

impl Contact {
    pub fn is_empty(&self) -> bool {
        [&self.name, &self.role, &self.phone, &self.email].into_iter().all(|t| t.trim().is_empty())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientInfo {
    pub contacts: Vec<Contact>,
    /// Numéro de contrat.
    pub contract: String,
    /// À lire avant d'intervenir.
    pub notes: String,
}

impl ClientInfo {
    pub fn is_empty(&self) -> bool {
        self.contract.trim().is_empty() && self.notes.trim().is_empty() && self.contacts.iter().all(Contact::is_empty)
    }

    /// Sans contact vide ni espace autour des champs.
    pub fn tidy(mut self) -> Self {
        for c in &mut self.contacts {
            for t in [&mut c.name, &mut c.role, &mut c.phone, &mut c.email] {
                *t = t.trim().to_string();
            }
        }
        self.contacts.retain(|c| !c.is_empty());
        self.contract = self.contract.trim().to_string();
        self.notes = self.notes.trim().to_string();
        self
    }
}
