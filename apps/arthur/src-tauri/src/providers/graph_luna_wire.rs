use crate::graph_v2::classification::{Completion, Descriptor, Failure, ProviderFailure};
use serde_json::{json, Value};

pub(super) const INPUT_CAP: u64 = 24_576;

pub(crate) fn request_pair(chat: &Value, desc: &Descriptor) -> (Value, Value) {
    assert_eq!(chat["model"].as_str(), desc.revision.as_deref());
    assert_eq!(chat["max_completion_tokens"], desc.max_output_tokens);
    let schema = &chat["response_format"]["json_schema"];
    assert_eq!(schema["strict"], true);
    let mut count = json!({
        "model":chat["model"], "input":chat["messages"], "truncation":"disabled",
        "text":{"format":{"type":"json_schema","name":schema["name"],"strict":true,"schema":schema["schema"]}}
    });
    if let Some(effort) = chat.get("reasoning_effort") {
        count["reasoning"] = json!({"effort":effort});
    }
    let mut generation = count.clone();
    generation["max_output_tokens"] = json!(desc.max_output_tokens);
    generation["store"] = json!(false);
    generation["service_tier"] = json!("default");
    if crate::providers::graph_semantic::exact_luna(desc) {
        // Explicit-only caching without any breakpoints prevents cache writes.
        generation["prompt_cache_options"] = json!({"mode":"explicit"});
    }
    if let Some(temperature) = chat.get("temperature") {
        generation["temperature"] = temperature.clone();
    }
    (count, generation)
}

pub(crate) fn validate_count(value: &Value) -> Result<u64, Failure> {
    if value["object"] != "response.input_tokens" {
        return Err(Failure::InvalidSchema);
    }
    let input = value["input_tokens"]
        .as_u64()
        .ok_or(Failure::InvalidSchema)?;
    if !(1..=INPUT_CAP).contains(&input) {
        return Err(Failure::Budget);
    }
    Ok(input)
}

pub(crate) fn decode_completion(
    response: &Value,
    desc: &Descriptor,
) -> Result<Completion, ProviderFailure> {
    let input_tokens = response["usage"]["input_tokens"].as_u64();
    let output_tokens = response["usage"]["output_tokens"].as_u64();
    let bad = |reason| ProviderFailure {
        reason,
        input_tokens,
        output_tokens,
    };
    let model = response["model"]
        .as_str()
        .ok_or_else(|| bad(Failure::InvalidSchema))?;
    if Some(model) != desc.revision.as_deref() {
        return Err(bad(Failure::ModelMismatch));
    }
    match response["status"].as_str() {
        Some("completed") => {}
        Some("incomplete") if response["incomplete_details"]["reason"] == "max_output_tokens" => {
            return Err(bad(Failure::Truncated))
        }
        Some("incomplete") if response["incomplete_details"]["reason"] == "content_filter" => {
            return Err(bad(Failure::Refused))
        }
        _ => return Err(bad(Failure::InvalidAssessment)),
    }
    let output = response["output"]
        .as_array()
        .ok_or_else(|| bad(Failure::InvalidSchema))?;
    let mut content = None;
    for item in output {
        match item["type"].as_str() {
            Some("reasoning") => continue,
            Some("message") if item["role"] == "assistant" => {}
            _ => return Err(bad(Failure::InvalidSchema)),
        }
        for part in item["content"]
            .as_array()
            .ok_or_else(|| bad(Failure::InvalidSchema))?
        {
            match part["type"].as_str() {
                Some("refusal") => return Err(bad(Failure::Refused)),
                Some("output_text") if content.is_none() => content = part["text"].as_str(),
                _ => return Err(bad(Failure::InvalidSchema)),
            }
        }
    }
    Ok(Completion {
        bytes: content
            .ok_or_else(|| bad(Failure::InvalidSchema))?
            .as_bytes()
            .to_vec(),
        reported_model: model.to_owned(),
        input_tokens,
        output_tokens,
    })
}
