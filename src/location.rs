use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct GeoLocation {
    pub latitude: f64,
    pub longitude: f64,
    pub city: String,
    pub region: String,
    pub country: String,
    pub timezone: Timezone,
}

#[derive(Debug, Deserialize)]
pub struct Timezone {
    pub id: String,
}

pub async fn fetch_location() -> Result<GeoLocation, reqwest::Error> {
    let response = reqwest::get("https://ipwho.is/")
        .await?
        .json::<GeoLocation>()
        .await?;
    Ok(response)
}
