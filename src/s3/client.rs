use anyhow::{Error, Result};
use minio::s3::{
    args::{BucketExistsArgs, ObjectConditionalReadArgs},
    client::Client,
    creds::StaticProvider,
    http::BaseUrl,
};

#[derive(Debug)]
pub struct MinioClient {
    pub client: Client,
}

impl MinioClient {
    pub fn new(server_url: &str, server_user: &str, server_pwd: &str) -> Self {
        let static_provider = StaticProvider::new(server_user, server_pwd, None);

        let client = Client::new(
            server_url.parse::<BaseUrl>().unwrap(),
            Some(Box::new(static_provider)),
            None,
            None,
        )
        .unwrap();
        MinioClient { client }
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
