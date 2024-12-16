use super::service::Service;
use crate::chain::node::ServiceNodeCall;
use alloy::primitives::{Address, U256};
use async_trait::async_trait;
use common::tee::verifier::TEEVerifier;
use log::*;
use std::collections::HashMap;
use verifier::{gcp_verifier::GcpVerifier, snp_verifier::SnpVerifier};
use tokio::runtime::Runtime;

pub struct Inference {
    name: String,
    tee_verifiers: HashMap<i32, Box<dyn TEEVerifier>>,
}

impl Inference {
    pub fn new(name: &str) -> Option<Self> {
        let mut tee_verifiers = HashMap::new();
        let image_reference =
            "asia-docker.pkg.dev/bionic-mercury-421809/aizel/aizel_inference:0.0.1";
        let image_digest =
            "sha256:01070a858de7f4874b3bbf69c0ab42862342b39d5c1b48c7ef55fb84231f8d31";
        let audience = "http://aizel.com";
        let issuer = "https://confidentialcomputing.googleapis.com";
        let gcp_verifier = GcpVerifier::new(
            image_reference.to_string(),
            image_digest.to_string(),
            audience.to_string(),
            issuer.to_string(),
        );
        tee_verifiers.insert(
            i32::from(gcp_verifier.get_type().unwrap()),
            Box::new(gcp_verifier) as Box<dyn TEEVerifier>,
        );

		let runtime = Runtime::new().unwrap();
		let snp_verifier_res = runtime.block_on(async {
			SnpVerifier::new().await
		});
        let snp_verifier = match snp_verifier_res {
            Ok(v) => v,
            Err(e) => {
                error!("create SnpGpu verifier failed: {:?}", e);
                return None;
            }
        };
        tee_verifiers.insert(
            i32::from(snp_verifier.get_type().unwrap()),
            Box::new(snp_verifier) as Box<dyn TEEVerifier>,
        );

        Some(Self {
            name: name.to_owned(),
            tee_verifiers,
        })
    }
}

#[async_trait]
impl Service for Inference {
    fn service_name(&self) -> String {
        self.name.clone()
    }

    async fn service_handler(
        &self,
        snc: ServiceNodeCall,
        service_node_addr: Address,
        req_id: U256,
        service_nodeid: U256,
        report: String,
    ) -> u32 {
        let tee_type = snc
            .inference_node_get_tee_type(service_node_addr, service_nodeid)
            .await as i32;
        let verifier_runner = match self.tee_verifiers.get(&tee_type) {
            Some(&ref runner) => runner,
            None => {
                return 2;
            }
        };

        info!(
            "service_handler: req id: {}, report is: {}",
            req_id,
            report.clone()
        );
        let verify_res = match verifier_runner.verify(report, true).await {
            Ok(_res) => {
                info!("service handler: req id: {}, verify returns yes", req_id);
                1
            }
            Err(e) => {
                info!(
                    "service hadnler: req id: {}, verify returns no, error: {:?}",
                    req_id, e
                );
                0
            }
        };

        verify_res
    }
}
