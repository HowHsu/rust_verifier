use super::client::MinioClient;
use anyhow::{anyhow, Result};
use reqwest::{Client, StatusCode};
use std::env;

#[allow(dead_code)]
pub struct DataNode {
    c: MinioClient,
}

#[allow(dead_code)]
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

pub async fn anonymous_get_report(data_node_url: &str, report_hash: String) -> Result<String> {
    let client = Client::new();
    let response = client
        .get(format!("{}/inference-report/{}", data_node_url, report_hash).as_str())
        .send()
        .await?;
    println!("{:?}", response);

    match response.status() {
        StatusCode::OK => {}
        err_res => return Err(anyhow!("response status not 200 OK: {}", err_res)),
    }

    let text = response.text().await?;

    Ok(text)
}
