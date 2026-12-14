use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{debug, error, info, warn};

use ashpd::desktop::Request;
use ashpd::desktop::inhibit::{InhibitFlags, InhibitProxy};
use ashpd::enumflags2::{BitFlags, make_bitflags};

#[derive(Clone)]
pub struct CaffeineBackend {
    state: Arc<Mutex<BackendState>>,
}

#[derive(Debug, Default)]
struct BackendState {
    inhibit_handle: Option<Request<()>>,
}

impl CaffeineBackend {
    pub fn new() -> Self {
        info!("CaffeineBackend initialized");
        Self {
            state: Arc::new(Mutex::new(BackendState::default())),
        }
    }

    /// Caffeine inhibits idle only. COSMIC's portal rejects any request that includes other
    /// flags ("Inhibiting other than idle not supported"), which would make the whole request
    /// fail. On COSMIC automatic suspend is an idle action, so blocking idle also keeps the
    /// machine from suspending on its own.
    fn inhibit_flags() -> BitFlags<InhibitFlags> {
        make_bitflags!(InhibitFlags::{Idle})
    }

    pub async fn inhibit(&self, reason: &str) -> Result<(), String> {
        info!("Attempting to inhibit idle via XDG portal, reason: {reason}");

        {
            let state = self.state.lock().await;
            if state.inhibit_handle.is_some() {
                warn!("Already inhibiting, skipping duplicate request");
                return Ok(());
            }
        }

        let proxy = InhibitProxy::new().await.map_err(|e| {
            let msg = format!("Failed to create InhibitProxy: {}", e);
            error!("{}", msg);
            msg
        })?;

        debug!("InhibitProxy created successfully");

        let flags = Self::inhibit_flags();
        let request = proxy.inhibit(None, flags, reason).await.map_err(|e| {
            let msg = format!("Failed to call inhibit: {}", e);
            error!("{}", msg);
            debug!("D-Bus error details: {:?}", e);
            msg
        })?;

        debug!("Inhibit request successful, handle obtained");
        info!("Screen inhibition activated successfully");

        let mut state = self.state.lock().await;
        state.inhibit_handle = Some(request);

        Ok(())
    }

    pub async fn uninhibit(&self) -> Result<(), String> {
        info!("Attempting to uninhibit (release idle lock)");

        let mut state = self.state.lock().await;

        if let Some(handle) = state.inhibit_handle.take() {
            debug!("Closing inhibit handle");
            handle.close().await.map_err(|e| {
                let msg = format!("Failed to close inhibit handle: {}", e);
                error!("{}", msg);
                debug!("D-Bus error details: {:?}", e);
                msg
            })?;

            info!("Screen idle inhibition released successfully");
            Ok(())
        } else {
            warn!("No active inhibition to release");
            Ok(())
        }
    }
}

impl Drop for CaffeineBackend {
    fn drop(&mut self) {
        debug!("CaffeineBackend dropped");
    }
}
