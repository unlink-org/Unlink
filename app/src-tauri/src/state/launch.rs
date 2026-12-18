//! Starting a game: the app asks Steam to start it (Steam starts SteamVR as the game needs).
//! Steam does not report back, so the state is "asked", not "running".

use serde::Serialize;

#[derive(Serialize, PartialEq, Eq, Debug, Clone)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum LaunchView {
    Idle,
    /// Steam was asked to start the game.
    #[serde(rename_all = "camelCase")]
    Running {
        game_id: String,
    },
}

#[derive(Default)]
pub struct LaunchSlot(Option<String>);

impl LaunchSlot {
    pub fn start(&mut self, game_id: String) {
        self.0 = Some(game_id);
    }
    pub fn clear(&mut self) {
        self.0 = None;
    }
    pub fn view(&self) -> LaunchView {
        match &self.0 {
            Some(id) => LaunchView::Running {
                game_id: id.clone(),
            },
            None => LaunchView::Idle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asked_then_cleared() {
        let mut slot = LaunchSlot::default();
        assert_eq!(slot.view(), LaunchView::Idle);
        slot.start("10".into());
        assert_eq!(
            slot.view(),
            LaunchView::Running {
                game_id: "10".into()
            }
        );
        slot.clear();
        assert_eq!(slot.view(), LaunchView::Idle);
    }
}
