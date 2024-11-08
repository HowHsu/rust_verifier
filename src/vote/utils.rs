use alloy::primitives::{PrimitiveSignature, U256};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct Vote {
    pub res: bool,
    pub req_id: U256,
    pub signature: PrimitiveSignature,
    pub ver_id: U256,
}
