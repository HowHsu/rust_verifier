use alloy::primitives::{Signature, U256};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct Vote {
    pub res: bool,
    pub req_id: U256,
    pub signature: Signature,
    pub ver_id: U256,
}
