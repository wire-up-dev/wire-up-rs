use serde_json::{Map, Value};

pub const MAX_LENGTH: usize = 20_000;

pub fn nodes(json: &str) -> Option<Vec<Map<String, Value>>> {
    let json = json.trim();

    if json.is_empty() {
        return Some(Vec::new());
    }

    let decoded: Value = serde_json::from_str(json).ok()?;
    let items = match decoded {
        Value::Array(items) if !items.is_empty() => items,
        Value::Object(map) if !map.is_empty() => match map.get("@graph") {
            Some(Value::Array(graph)) => graph.clone(),
            Some(Value::Object(graph)) if !graph.is_empty() => graph.values().cloned().collect(),
            _ => vec![Value::Object(map)],
        },
        _ => return None,
    };

    let mut nodes = Vec::new();

    for item in items {
        let Value::Object(mut node) = item else {
            return None;
        };

        if node.is_empty() || !has_type(&node) {
            return None;
        }

        node.remove("@context");
        nodes.push(node);
    }

    (!nodes.is_empty()).then_some(nodes)
}

fn has_type(node: &Map<String, Value>) -> bool {
    match node.get("@type") {
        Some(Value::String(kind)) => !kind.is_empty(),
        Some(Value::Array(kinds)) => {
            !kinds.is_empty()
                && kinds
                    .iter()
                    .all(|kind| kind.as_str().is_some_and(|kind| !kind.is_empty()))
        }
        _ => false,
    }
}
