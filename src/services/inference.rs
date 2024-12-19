use super::service::Service;
use crate::chain::node::ServiceNodeCall;
use alloy::primitives::{Address, U256};
use async_trait::async_trait;
use common::tee::verifier::TEEVerifier;
use log::*;
use std::collections::HashMap;
use verifier::{gcp_verifier::GcpVerifier, snp_verifier::SnpVerifier};

pub struct Inference {
    name: String,
    pub tee_verifiers: HashMap<i32, Box<dyn TEEVerifier>>,
}

impl Inference {
    pub async fn new(name: &str) -> Option<Self> {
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

        let snp_verifier_res = SnpVerifier::new().await;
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

#[cfg(test)]
mod tests {
    use super::*;
    use common::tee::TEEType;

    #[tokio::test]
    async fn test_tee_type_snp_gpu() {
        let test_infer = Inference::new("test_inference").await.unwrap();
        let gpu_type = TEEType::SnpGpu as i32;
        let verifier_runner = test_infer.tee_verifiers.get(&gpu_type);
        assert_eq!(verifier_runner.is_some(), true);

        let report = "AgAAAAAAAAAAAAMAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAEAAAAIAAAAAAATSAMAAAAAAAAAAAAAAAAAAAANrPpp+25hSF8Q/wzBOvgSUwC5SlwQ5VKj+YVE7JLjwBvEUTXV+4MnyGiCYL/Ywqfy78A3bWwySC9DiPhHQEpr9ktQJzajiDnAxSeUF6gHEjAsVeKXJoEntuq+UQA4SsOTxSDVK8HTMfCAwdv4S6lTAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAbsBmN09V/3hkHeofE5hFe9eXYJ+BIk+nJZsAu2TGVFf//////////////////////////////////////////CAAAAAAAE0gAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAADp+GeopLkIcz2aAcW4RlKRc8Nz3IJTJfi8ydPSNnUfL19C+r72g6eqgP8MvJwxnUVGwFRSQzXveGn0o+fSxY7wCAAAAAAAE0ggNwEAIDcBAAgAAAAAABNIAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA3arntLzlDXBC64Lxni14TgJ5Mmo8+pfVO2BN/7ekCg9Gnu3UvrUcyYnsvNSew9z/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAUqpf9Iv0Z/l+iGip6rZen9Tdvx+GPRnx6pODDmb7osDR9CaP9hLAMvh0JosMLJr2AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        verifier_runner
            .unwrap()
            .verify(report.to_owned(), true)
            .await
            .unwrap();
    }
}
