use std::sync::{Arc, RwLock};
use tabrust_core::{CancelRegistry, DatasetRegistry};

#[derive(Default)]
pub struct AppState {
    pub registry: Arc<RwLock<DatasetRegistry>>,
    pub cancels: CancelRegistry,
}
