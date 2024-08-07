use anyhow::{Error, Result};
use lazy_static::lazy_static;
use minio::s3::{
    args::{BucketExistsArgs, ObjectConditionalReadArgs},
    client::Client,
    creds::StaticProvider,
    http::BaseUrl,
};
use std::env;

lazy_static! {
    static ref MINIO_CLIENT: MinioClient = MinioClient::default();
}

#[derive(Debug)]
pub struct MinioClient {
    pub client: Client,
}

impl Default for MinioClient {
    fn default() -> Self {
        let base_url = env::var("DATA_NODE_URL")
            .unwrap()
            .parse::<BaseUrl>()
            .unwrap();

        let static_provider = StaticProvider::new(
            env::var("DATA_NODE_USER").unwrap().as_str(),
            env::var("DATA_NODE_PWD").unwrap().as_str(),
            None,
        );

        let client = Client::new(base_url, Some(Box::new(static_provider)), None, None).unwrap();
        MinioClient { client }
    }
}

impl MinioClient {
    pub fn new(data_node_url: &str) -> Self {
        let static_provider = StaticProvider::new(
            env::var("DATA_NODE_USER").unwrap().as_str(),
            env::var("DATA_NODE_PWD").unwrap().as_str(),
            None,
        );

        let client = Client::new(
            data_node_url.parse::<BaseUrl>().unwrap(),
            Some(Box::new(static_provider)),
            None,
            None,
        )
        .unwrap();
        MinioClient { client }
    }

    pub fn get<'a>() -> &'a Self {
        &MINIO_CLIENT
    }

    pub async fn download_string(
        &self,
        bucket_name: String,
        object_name: String,
    ) -> Result<String> {
        // Check 'bucket_name' bucket exist or not.
        self.bucket_exists(bucket_name.clone()).await?;

        let resp = self
            .client
            .get_object_old(&ObjectConditionalReadArgs::new(&bucket_name, &object_name).unwrap())
            .await
            .map_err(|e| Error::new(e))?;

        let text = resp.text().await.unwrap();
        Ok(text)
    }

    async fn bucket_exists(&self, bucket_name: String) -> Result<()> {
        // Check 'bucket_name' bucket exist or not.
        match self
            .client
            .bucket_exists(&BucketExistsArgs::new(&bucket_name).unwrap())
            .await
        {
            Ok(exists) => {
                if !exists {
                    return Err(Error::msg(format!(
                        "bucket: ({}) doesnt exist",
                        bucket_name
                    )));
                }
                Ok(())
            }
            Err(e) => Err(Error::new(e)),
        }
    }
}
