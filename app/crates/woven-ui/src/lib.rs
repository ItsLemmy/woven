pub mod capsule;
pub mod cell;
pub mod chrome;
pub mod earlier;
pub mod edge_sense;
pub mod field;
pub mod glass;
pub mod kept;
pub mod layout;
pub mod model;
pub mod site_controls;
pub mod tokens;
pub mod view;

pub use capsule::{Capsule, Top};
pub use chrome::Mode;
pub use edge_sense::{Edge, Poke, Slimming};
pub use field::{Field, Open};
pub use model::{Agent, AgentState, Snapshot, TabInfo};
pub use site_controls::Site;
pub use view::{Act, Host, Pane, WovenShell};

pub fn enabled() -> bool {
    std::env::var("BROWSER_UI").is_ok_and(|ui| ui.trim() == "2")
}
