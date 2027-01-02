//! Whether the desktop asks programs to move less, as the settings of GNOME and KDE let people
//! choose. The XDG desktop portal tells it.

use ashpd::desktop::settings::{ReducedMotion, Settings};
use futures::StreamExt;

/// Tells `listener` whether less is to move, now and whenever that changes, until it answers that
/// it doesn't listen any more. It hears nothing where the portal doesn't say.
pub async fn follow(mut listener: impl FnMut(bool) -> bool) {
    if let Err(error) = listen(&mut listener).await {
        tracing::debug!("The desktop doesn't say whether less is to move: {error}");
    }
}

async fn listen(listener: &mut impl FnMut(bool) -> bool) -> ashpd::Result<()> {
    let settings = Settings::new().await?;
    // Listens first, so that no change is between the two
    let mut changes = std::pin::pin!(settings.receive_reduced_motion_changed().await?);
    let mut motion = settings.reduced_motion().await?;
    while listener(motion == ReducedMotion::ReducedMotion) {
        match changes.next().await {
            Some(changed) => motion = changed,
            None => break,
        }
    }
    Ok(())
}
