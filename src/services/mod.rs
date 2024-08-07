mod inference;
pub mod service;

use inference::Inference;
use service::Service;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

type ServiceMap = Arc<RwLock<HashMap<String, Box<dyn Service>>>>;
pub fn init_services() -> ServiceMap {
    let mut services = HashMap::new();
    let service = Box::new(Inference::new("Inference")) as Box<dyn Service>;
    services.insert(service.service_name(), service);

    Arc::new(RwLock::new(services))
}
