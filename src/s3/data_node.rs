use super::client::MinioClient;
use std::env;

pub struct DataNode {
    c: MinioClient,
}

impl DataNode {
    pub fn new(data_node_url: &str) -> Self {
        Self {
            c: MinioClient::new(
                data_node_url,
                env::var("AIZEL_DATA_NODE_USER").unwrap().as_str(),
                env::var("AIZEL_DATA_NODE_PWD").unwrap().as_str(),
            ),
        }
    }

    pub async fn get_report(&self, report_hash: String) -> String {
        self.c
            .download_string("inference-report".to_owned(), report_hash)
            .await
            .unwrap()
    }
}
