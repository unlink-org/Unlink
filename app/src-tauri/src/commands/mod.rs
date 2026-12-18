pub mod app;
pub mod headsets;
pub mod launch;
pub mod library;
pub mod settings;
pub mod setup;

use std::sync::PoisonError;

fn poisoned<T>(_: PoisonError<T>) -> String {
    "application state is unavailable".into()
}
