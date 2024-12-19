mod inference;
pub mod service;

use inference::Inference;
use service::Service;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

type ServiceMap = Arc<RwLock<HashMap<String, Box<dyn Service>>>>;
pub async fn init_services() -> ServiceMap {
    let mut services = HashMap::new();
    let infer = Inference::new("Inference").await;
    if !infer.is_none() {
        let service = Box::new(infer.unwrap()) as Box<dyn Service>;
        services.insert(service.service_name(), service);
    }
    Arc::new(RwLock::new(services))
}
