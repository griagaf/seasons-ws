//! Translate the platform key sample to the core gesture state.
use super::MoldKey;
pub(super) fn mold_key() -> MoldKey {
    match seasons_platform::mold_key() {
        seasons_platform::MoldKey::Released => MoldKey::Released,
        seasons_platform::MoldKey::Held => MoldKey::Held,
        seasons_platform::MoldKey::Cancelled => MoldKey::Cancelled,
    }
}
