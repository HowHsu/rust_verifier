use super::service::Service;
use alloy::primitives::U256;
use common::tee::{verifier::TEEVerifier, TEEType};
use std::collections::HashMap;
use tokio::runtime::Runtime;
use verifier::gcp_verifier::GcpVerifier;

#[derive(Clone)]
pub struct Inference {
    name: String,
    // should be HashMap<i32, dyn TeeVerifier>, but cannot 'cause return value of verify
    tee_verifiers: HashMap<u32, GcpVerifier>,
}

impl Inference {
    pub fn new(name: &str) -> Self {
        let mut tee_verifiers = HashMap::new();
        let image_reference =
            "asia-docker.pkg.dev/bionic-mercury-421809/aizel/aizel_inference:0.1.0";
        let image_digest =
            "sha256:01070a858de7f4874b3bbf69c0ab42862342b39d5c1b48c7ef55fb84231f8d31";
        let audience = "https://sts.googleapis.com";
        let issuer = "https://confidentialcomputing.googleapis.com";
        let gcp_verifier = GcpVerifier::new(
            image_reference.to_string(),
            image_digest.to_string(),
            audience.to_string(),
            issuer.to_string(),
        );
        tee_verifiers.insert(
            i32::from(gcp_verifier.get_type().unwrap()) as u32,
            gcp_verifier,
        );

        Self {
            name: name.to_owned(),
            tee_verifiers,
        }
    }
}

impl Service for Inference {
    fn service_name(&self) -> String {
        self.name.clone()
    }

    fn service_handler(&self, _req_id: U256, report: String) -> u32 {
        let rt = Runtime::new().unwrap();
        let tee_type = 0;
        let verifier_runner = match self.tee_verifiers.get(&tee_type) {
            Some(&ref runner) => runner.clone(),
            None => {
                return 2;
            }
        };

        println!("report is: {}", report.clone());
        let verify_res = match rt.block_on(verifier_runner.verify(report, false)) {
            Ok(_res) => {
                println!("no error");
                1
            }
            Err(e) => {
                println!("verify error: {:?}", e);
                0
            }
        };

        println!("the verify res is: {}", verify_res);

        0
    }
}
