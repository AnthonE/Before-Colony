//! What the colony owes pilots for the retired cylinder's homes, shared by every session
//! ([`bc_econ::homes`]), and its file in the data directory: the old register's, which is settled as
//! the server opens it and written back with no homes left in it, before anyone's paid from it.

use std::path::PathBuf;
use std::sync::Mutex;

use bc_econ::homes::Homes;

use crate::pilots::write_atomically;

pub struct HomeRegister {
    homes: Mutex<Homes>,
    path: Option<PathBuf>,
    saving: tokio::sync::Mutex<()>,
}

impl HomeRegister {
    /// What the register at `path` leaves owed (nothing, if there's no such file). A file that can't
    /// be read is left as it is, for a person to look at: nobody's paid from it, and nothing's
    /// written over it.
    pub fn open(path: Option<PathBuf>) -> Self {
        let mut path = path.filter(|p| p.exists());
        let mut homes = Homes::default();
        if let Some(p) = &path {
            let read = std::fs::read(p)
                .map_err(|e| e.to_string())
                .and_then(|bytes| serde_json::from_slice::<Homes>(&bytes).map_err(|e| e.to_string()));
            let settled = read.and_then(|mut h| {
                let n = h.settle();
                if n > 0 {
                    // Kept as it was, beside it.
                    let old = p.with_extension("before-refund.json");
                    std::fs::copy(p, &old).map_err(|e| e.to_string())?;
                    let bytes = serde_json::to_vec(&h).map_err(|e| e.to_string())?;
                    write_atomically(p, &bytes).map_err(|e| e.to_string())?;
                    tracing::info!(homes = n, pilots = h.waiting(), "the retired cylinder's homes settled");
                }
                Ok(h)
            });
            match settled {
                Ok(h) => homes = h,
                Err(e) => {
                    tracing::error!("the register of homes can't be settled, so nobody's paid back: {e}");
                    path = None;
                }
            }
        }
        Self { homes: Mutex::new(homes), path, saving: tokio::sync::Mutex::new(()) }
    }

    /// Runs `f` on the register.
    pub fn with<R>(&self, f: impl FnOnce(&mut Homes) -> R) -> R {
        let mut h = self.homes.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut h)
    }

    /// Writes the register to its file, if it has one (one write at a time).
    pub async fn save(&self) {
        let Some(path) = self.path.clone() else { return };
        let _one = self.saving.lock().await;
        let bytes = match self.with(|h| serde_json::to_vec(h)) {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!("register of homes: {e}");
                return;
            }
        };
        match tokio::task::spawn_blocking(move || write_atomically(&path, &bytes)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::warn!("register of homes not saved: {e}"),
            Err(e) => tracing::warn!("register of homes not saved: {e}"),
        }
    }
}
