use schemars::{generate::SchemaSettings, JsonSchema};
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead};

#[derive(Serialize, Deserialize, JsonSchema)]
enum Version {
    #[serde(rename = "v1")]
    V1,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    version: Version,
    document_id: String,
    #[schemars(range(max = 4294967295u32))]
    document_version: u32,
    disk_revision: Option<String>,
    text: String,
}

fn main() {
    let mut settings = SchemaSettings::draft2020_12();
    settings.inline_subschemas = true;
    let schema = settings.into_generator().into_root_schema_for::<Snapshot>();
    println!("{}", serde_json::to_string(&schema).unwrap());
    // stdin contains only the probe's synthetic vectors.
    for line in io::stdin().lock().lines().take(32) {
        let value = line.unwrap();
        match serde_json::from_str::<Snapshot>(&value) {
            Ok(item) => println!("{}", serde_json::to_string(&item).unwrap()),
            Err(_) => println!("null"),
        }
    }
}
