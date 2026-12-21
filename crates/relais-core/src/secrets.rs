//! Coffre des mots de passe : Gestionnaire d'identification Windows,
//! une entrée générique `Relais/<uuid>` par connexion.

use anyhow::Result;
use uuid::Uuid;

const SERVICE: &str = "Relais";

fn slot(id: Uuid) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, &id.to_string())
}

pub fn set_password(id: Uuid, password: &str) -> Result<()> {
    slot(id)?.set_password(password)?;
    Ok(())
}

pub fn get_password(id: Uuid) -> Result<Option<String>> {
    match slot(id)?.get_password() {
        Ok(p) => Ok(Some(p)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn delete_password(id: Uuid) -> Result<()> {
    match slot(id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
}
