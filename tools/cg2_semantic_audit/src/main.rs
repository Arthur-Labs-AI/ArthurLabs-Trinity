mod legacy_retrieval;
#[path = "../../../apps/arthur/src-tauri/src/graph_v2/retrieval.rs"]
mod retrieval;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::{self, Read},
    sync::atomic::AtomicBool,
};
#[derive(Deserialize)]
struct Doc {
    endpoint: retrieval::Endpoint,
    text: String,
    vector: Option<Vec<f32>>,
}
#[derive(Deserialize)]
struct Input {
    #[serde(default)]
    legacy: bool,
    #[serde(default)]
    selection_only: bool,
    docs: Vec<Doc>,
    focus: String,
    partial: bool,
}
fn main() {
    let mut s = String::new();
    io::stdin().read_to_string(&mut s).unwrap();
    let inp: Input = serde_json::from_str(&s).unwrap();
    if inp.legacy {
        let docs: Vec<_> = inp
            .docs
            .into_iter()
            .map(|d| legacy_retrieval::Document {
                endpoint: serde_json::from_value(serde_json::to_value(d.endpoint).unwrap())
                    .unwrap(),
                text: d.text,
                vector: d.vector,
            })
            .collect();
        let p = legacy_retrieval::Policy::default();
        let result = legacy_retrieval::discover(
            &docs,
            &inp.focus,
            &BTreeMap::new(),
            false,
            inp.partial,
            false,
            &p,
            &AtomicBool::new(false),
        )
        .unwrap();
        if inp.selection_only {
            println!("{}", serde_json::json!({"selected":result}));
            return;
        }
        let mut all = p.clone();
        all.minimum = 10000;
        all.initial = 10000;
        all.maximum = 10000;
        all.per_object = 10000;
        let ranks = legacy_retrieval::discover(
            &docs,
            &inp.focus,
            &BTreeMap::new(),
            false,
            inp.partial,
            false,
            &all,
            &AtomicBool::new(false),
        )
        .unwrap();
        println!(
            "{}",
            serde_json::json!({"selected":result,"ranked":ranks.candidates})
        );
        return;
    }
    let docs = inp
        .docs
        .into_iter()
        .map(|d| retrieval::Document {
            endpoint: d.endpoint,
            text: d.text,
            vector: d.vector,
        })
        .collect::<Vec<_>>();
    let p = retrieval::Policy::default();
    let stop = AtomicBool::new(false);
    let d = retrieval::discover(
        &docs,
        &inp.focus,
        &BTreeMap::new(),
        false,
        inp.partial,
        false,
        &p,
        &stop,
    )
    .unwrap();
    if inp.selection_only {
        println!("{}", serde_json::json!({"selected":d}));
        return;
    }
    let mut all = p.clone();
    all.minimum = 10000;
    all.initial = 10000;
    all.maximum = 10000;
    all.per_object = 10000;
    let ranks = retrieval::discover(
        &docs,
        &inp.focus,
        &BTreeMap::new(),
        false,
        inp.partial,
        false,
        &all,
        &stop,
    )
    .unwrap();
    println!(
        "{}",
        serde_json::json!({"selected":d,"ranked":ranks.candidates})
    );
}
