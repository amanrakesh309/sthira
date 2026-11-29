//! Save-before-close handshakes distinguish an application Quit from closing a window.
use std::sync::Mutex;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CloseAction {
    Window,
    Quit,
}
#[derive(Default)]
struct Pending {
    sequence: u64,
    request: Option<(u64, CloseAction)>,
}
#[derive(Default)]
pub struct CloseRequests(Mutex<Pending>);
impl CloseRequests {
    pub fn request(&self, action: CloseAction) -> u64 {
        let mut value = self.0.lock().unwrap_or_else(|e| e.into_inner());
        value.sequence = value.sequence.wrapping_add(1).max(1);
        let id = value.sequence;
        value.request = Some((id, action));
        id
    }
    pub fn confirm(&self, id: Option<u64>) -> Result<CloseAction, String> {
        let mut value = self.0.lock().map_err(|_| "Close state unavailable.")?;
        match (id, value.request) {
            (Some(id), Some((pending, action))) if id == pending => {
                value.request = None;
                Ok(action)
            }
            // Compatibility for older renderers that did not receive a numbered request.
            (None, None) => Ok(CloseAction::Window),
            _ => Err("The close request changed. Your window was kept open.".into()),
        }
    }
    pub fn cancel(&self, id: u64) {
        if let Ok(mut value) = self.0.lock() {
            if value.request.is_some_and(|(pending, _)| pending == id) {
                value.request = None;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_reply_or_cancel_cannot_close_a_newer_request() {
        let state = CloseRequests::default();
        let old = state.request(CloseAction::Quit);
        let current = state.request(CloseAction::Window);
        assert!(state.confirm(Some(old)).is_err());
        state.cancel(old);
        assert_eq!(state.confirm(Some(current)).unwrap(), CloseAction::Window);
        assert!(state.confirm(Some(current)).is_err());
    }
    #[test]
    fn failed_quit_does_not_turn_a_later_window_close_into_quit() {
        let state = CloseRequests::default();
        let quit = state.request(CloseAction::Quit);
        state.cancel(quit);
        let window = state.request(CloseAction::Window);
        assert_eq!(state.confirm(Some(window)).unwrap(), CloseAction::Window);
    }
    #[test]
    fn quit_requires_its_current_explicit_confirmation() {
        let state = CloseRequests::default();
        let quit = state.request(CloseAction::Quit);
        assert!(state.confirm(None).is_err());
        assert_eq!(state.confirm(Some(quit)).unwrap(), CloseAction::Quit);
        assert_eq!(state.confirm(None).unwrap(), CloseAction::Window);
    }
}
