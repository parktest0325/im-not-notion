//! B74. The UI passes filters only. Project paths, SQL and engine settings stay in Rust.
use serde::{Deserialize, Serialize};
use typeshare::typeshare;

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum VisitGroup {
    Events,
    Addresses,
    Pages,
    Locations,
    // B147. Source site or direct, internal and historical classifications.
    Referrers,
    Posts,
    Regions,
}

// B160. Exclusions describe a value in the report, never a SQL expression.
#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisitField {
    Ip,
    Path,
    Country,
    Referrer,
    Source,
    Client,
    ClientName,
    Activity,
    Scope,
}

#[typeshare]
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisitExclusion {
    pub field: VisitField,
    pub value: String,
    // A city is scoped to its region and country, just like the positive filter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
}

#[typeshare]
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisitQuery {
    pub group: VisitGroup,
    pub page: u32,
    pub days: u16,
    pub exclude: Option<Vec<VisitExclusion>>,
    // B154. Filter the entire selected range on the connected server.
    pub activity: Option<String>,
    pub scope: Option<String>,
    pub source: Option<String>,
    pub client: Option<String>,
    // B157. Exact server-supplied program label, independent of the coarse type.
    pub client_name: Option<String>,
    pub prefix: Option<String>,
    pub search: Option<String>,
    pub ip: Option<String>,
    pub path: Option<String>,
    pub referrer: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
}

#[typeshare]
#[derive(Serialize, Deserialize)]
pub struct VisitCountry {
    pub country: String,
    pub country_code: Option<String>,
    #[typeshare(serialized_as = "f64")]
    pub views: u64,
}

#[typeshare]
#[derive(Serialize, Deserialize)]
pub struct VisitPlace {
    pub country: String,
    pub region: Option<String>,
    pub city: String,
    #[typeshare(serialized_as = "f64")]
    pub views: u64,
}

#[typeshare]
#[derive(Serialize, Deserialize)]
pub struct VisitPoint {
    pub country: String,
    pub region: Option<String>,
    pub city: String,
    pub latitude: f64,
    pub longitude: f64,
    #[typeshare(serialized_as = "f64")]
    pub views: u64,
}

#[typeshare]
#[derive(Serialize, Deserialize)]
pub struct VisitRow {
    pub activity: Option<String>,
    pub is_private: Option<u8>,
    pub source_kind: Option<String>,
    pub client: Option<String>,
    pub client_name: Option<String>,
    // B158. Available only on individual visits when recorded by the server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    // B159/B169. Tooltip and optional domain/path search. Filters use the source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referrer_url: Option<String>,
    #[typeshare(serialized_as = "Option<f64>")]
    pub failures: Option<u64>,
    pub ip: Option<String>,
    pub referrer: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    pub path: Option<String>,
    pub title: Option<String>,
    pub post_id: Option<String>,
    pub kind: Option<String>,
    #[typeshare(serialized_as = "Option<f64>")]
    pub visited_at: Option<i64>,
    #[typeshare(serialized_as = "Option<f64>")]
    pub views: Option<u64>,
    #[typeshare(serialized_as = "Option<f64>")]
    pub reads: Option<u64>,
    #[typeshare(serialized_as = "Option<f64>")]
    pub visitors: Option<u64>,
    #[typeshare(serialized_as = "Option<f64>")]
    pub events: Option<u64>,
}

#[typeshare]
#[derive(Serialize, Deserialize)]
pub struct VisitDestination {
    pub latitude: f64,
    pub longitude: f64,
    pub city: String,
}

// B75. Only the server's estimate travels with the report. Manual adjustments stay on the device.
#[typeshare]
#[derive(Serialize, Deserialize)]
pub struct VisitReport {
    pub available: bool,
    pub tracking: bool,
    pub details: bool,
    pub map_auto: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<VisitDestination>,
    pub geo: bool,
    pub has_history: bool,
    #[typeshare(serialized_as = "f64")]
    pub all_views: u64,
    #[typeshare(serialized_as = "f64")]
    pub all_reads: u64,
    #[typeshare(serialized_as = "f64")]
    pub visitors: u64,
    #[typeshare(serialized_as = "f64")]
    pub views: u64,
    #[typeshare(serialized_as = "f64")]
    pub reads: u64,
    #[typeshare(serialized_as = "f64")]
    pub events: u64,
    #[typeshare(serialized_as = "f64")]
    pub failures: u64,
    #[typeshare(serialized_as = "f64")]
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
    pub countries: Vec<VisitCountry>,
    // B146. Include places without coordinates in the country detail list.
    pub places: Vec<VisitPlace>,
    pub points: Vec<VisitPoint>,
    pub truncated_map: bool,
    pub rows: Vec<VisitRow>,
}
