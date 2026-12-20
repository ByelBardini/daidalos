//! O esquema que o `tools/list` publica: o subconjunto de JSON Schema que os
//! clientes MCP aceitam (Gemini, Codex e Cursor recusam ou perdem campos com
//! `$ref`, `oneOf`, `const`, `format` e tipo nulo). Só a forma publicada muda:
//! os parâmetros continuam desserializados pelo serde dos tipos.

use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::JsonObject;
use serde_json::{Value, json};

/// Troca o esquema de entrada (e o de saída, se houver) de cada ferramenta pelo
/// portátil.
pub(super) fn publish_portable_schemas<S>(router: &mut ToolRouter<S>) {
    for route in router.map.values_mut() {
        let tool = &mut route.attr;
        tool.input_schema = Arc::new(portable_schema(&tool.input_schema));
        if let Some(output) = tool.output_schema.take() {
            tool.output_schema = Some(Arc::new(portable_schema(&output)));
        }
    }
}

/// O esquema sem `$ref`, `$defs`, `$schema`, `oneOf`, `const`, `format` nem
/// tipo nulo, com a mesma forma de valor aceito.
pub(super) fn portable_schema(schema: &JsonObject) -> JsonObject {
    let definitions = match schema.get("$defs") {
        Some(Value::Object(definitions)) => definitions.clone(),
        _ => JsonObject::new(),
    };
    let mut root = portable_node(schema.clone(), &definitions);
    if root.get("type") == Some(&json!("object")) && !root.contains_key("properties") {
        root.insert("properties".into(), json!({}));
    }
    root
}

/// Nenhum tipo de parâmetro é recursivo; um que fosse estouraria a pilha aqui,
/// e o teste das 31 ferramentas acusaria.
fn portable_node(mut node: JsonObject, definitions: &JsonObject) -> JsonObject {
    let Some(mut inlined) = take_reference(&mut node, definitions) else {
        return without_refused_keywords(node, definitions);
    };
    inlined.extend(node);
    portable_node(inlined, definitions)
}

/// Tira o `$ref` do nó e devolve a definição a que ele aponta; um `$ref` que não
/// aponta para `$defs` fica, e o teste das ferramentas o acusa.
fn take_reference(node: &mut JsonObject, definitions: &JsonObject) -> Option<JsonObject> {
    let Some(Value::String(reference)) = node.get("$ref") else {
        return None;
    };
    let name = reference.strip_prefix("#/$defs/")?;
    let Some(Value::Object(definition)) = definitions.get(name) else {
        return None;
    };
    let definition = definition.clone();
    node.remove("$ref");
    Some(definition)
}

fn without_refused_keywords(mut node: JsonObject, definitions: &JsonObject) -> JsonObject {
    for keyword in ["$defs", "$schema", "format"] {
        node.remove(keyword);
    }
    let node: JsonObject = node
        .into_iter()
        .map(|(key, value)| {
            let value = portable_child(&key, value, definitions);
            (key, value)
        })
        .collect();
    let node = constant_as_enum(without_null_type(node));
    with_array_items(collapse_one_of(collapse_any_of(node)))
}

/// Só as palavras que contêm esquemas descem; `properties` é um mapa de nomes
/// (um campo pode se chamar `format`).
fn portable_child(key: &str, value: Value, definitions: &JsonObject) -> Value {
    match (key, value) {
        ("properties", Value::Object(fields)) => Value::Object(
            fields
                .into_iter()
                .map(|(name, field)| (name, portable_value(field, definitions)))
                .collect(),
        ),
        ("items" | "additionalProperties" | "anyOf" | "oneOf" | "allOf", value) => {
            portable_value(value, definitions)
        }
        (_, value) => value,
    }
}

fn portable_value(value: Value, definitions: &JsonObject) -> Value {
    match value {
        Value::Object(node) => Value::Object(portable_node(node, definitions)),
        Value::Array(nodes) => Value::Array(
            nodes
                .into_iter()
                .map(|node| portable_value(node, definitions))
                .collect(),
        ),
        other => other,
    }
}

/// `"type": ["string", "null"]` vira `"type": "string"`.
fn without_null_type(mut node: JsonObject) -> JsonObject {
    let Some(Value::Array(kinds)) = node.get_mut("type") else {
        return node;
    };
    let kinds = std::mem::take(kinds);
    let mut kinds: Vec<Value> = kinds.into_iter().filter(|kind| kind != "null").collect();
    let kind = match kinds.len() {
        1 => kinds.remove(0),
        _ => Value::Array(kinds),
    };
    node.insert("type".into(), kind);
    node
}

fn constant_as_enum(mut node: JsonObject) -> JsonObject {
    if let Some(constant) = node.remove("const") {
        node.insert("enum".into(), json!([constant]));
    }
    node
}

/// `anyOf` de um tipo com nulo vira o tipo; a descrição do campo vence a da
/// definição.
fn collapse_any_of(mut node: JsonObject) -> JsonObject {
    let Some(Value::Array(variants)) = node.remove("anyOf") else {
        return node;
    };
    let mut variants: Vec<Value> = variants
        .into_iter()
        .filter(|variant| !is_null_type(variant))
        .collect();
    if let [Value::Object(single)] = variants.as_mut_slice() {
        let mut collapsed = std::mem::take(single);
        collapsed.extend(node);
        return collapsed;
    }
    node.insert("anyOf".into(), Value::Array(variants));
    node
}

fn is_null_type(variant: &Value) -> bool {
    variant.get("type") == Some(&json!("null"))
}

/// `oneOf` de constantes vira um `enum`; o de objetos marcados, `anyOf` (a
/// marca já distingue as variantes).
fn collapse_one_of(mut node: JsonObject) -> JsonObject {
    let Some(Value::Array(variants)) = node.remove("oneOf") else {
        return node;
    };
    let Some(constants) = constants_of(&variants) else {
        node.insert("anyOf".into(), Value::Array(variants));
        return node;
    };
    node.insert("type".into(), json!("string"));
    node.insert("enum".into(), Value::Array(constants));
    let own = node
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let parts = [own.to_owned(), described_constants(&variants)];
    let description: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    insert_description(&mut node, description.join("\n"));
    node
}

/// Os valores, quando toda variante é só uma lista de valores.
fn constants_of(variants: &[Value]) -> Option<Vec<Value>> {
    let lists = variants.iter().map(|variant| {
        let is_constant = variant.get("properties").is_none();
        variant
            .get("enum")
            .and_then(Value::as_array)
            .filter(|_| is_constant)
    });
    let lists: Option<Vec<&Vec<Value>>> = lists.collect();
    Some(lists?.into_iter().flatten().cloned().collect())
}

/// "`lkmap`: Lorkarium file." para cada constante que tinha descrição.
fn described_constants(variants: &[Value]) -> String {
    let lines = variants.iter().filter_map(|variant| {
        let [value] = variant.get("enum")?.as_array()?.as_slice() else {
            return None;
        };
        let description = variant.get("description")?.as_str()?;
        Some(format!(
            "`{}`: {description}",
            value.as_str().unwrap_or_default()
        ))
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn insert_description(node: &mut JsonObject, description: String) {
    if !description.is_empty() {
        node.insert("description".into(), Value::String(description));
    }
}

fn with_array_items(mut node: JsonObject) -> JsonObject {
    if node.get("type") == Some(&json!("array")) && !node.contains_key("items") {
        node.insert("items".into(), json!({}));
    }
    node
}

#[cfg(test)]
mod tests {
    use super::*;

    fn portable(schema: Value) -> Value {
        match schema {
            Value::Object(schema) => Value::Object(portable_schema(&schema)),
            not_an_object => not_an_object,
        }
    }

    #[test]
    fn a_reference_becomes_the_definition_in_place() {
        let schema = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": { "kind": { "$ref": "#/$defs/Kind", "description": "What." } },
            "$defs": { "Kind": { "type": "string", "enum": ["door", "window"] } }
        });
        let expected = json!({
            "type": "object",
            "properties": {
                "kind": { "type": "string", "enum": ["door", "window"], "description": "What." }
            }
        });
        assert_eq!(portable(schema), expected);
    }

    #[test]
    fn a_nullable_type_list_becomes_the_type() {
        let schema = json!({ "type": ["string", "null"], "description": "Name." });
        assert_eq!(
            portable(schema),
            json!({ "type": "string", "description": "Name." })
        );
    }

    #[test]
    fn any_of_a_type_and_null_becomes_the_type_keeping_the_description() {
        let schema = json!({
            "type": "object",
            "properties": {
                "sort": {
                    "anyOf": [{ "$ref": "#/$defs/Sort" }, { "type": "null" }],
                    "description": "Default: edited."
                }
            },
            "$defs": { "Sort": { "type": "string", "enum": ["edited", "name"], "description": "Order." } }
        });
        let sort = json!({ "type": "string", "enum": ["edited", "name"], "description": "Default: edited." });
        let expected = json!({ "type": "object", "properties": { "sort": sort } });
        assert_eq!(portable(schema), expected);
    }

    #[test]
    fn one_of_constants_becomes_a_string_enum_with_their_descriptions() {
        let schema = json!({
            "description": "The file.",
            "oneOf": [
                { "type": "string", "enum": ["png", "jpg"] },
                { "type": "string", "const": "lkmap", "description": "Lorkarium file." }
            ]
        });
        let expected = json!({
            "type": "string",
            "enum": ["png", "jpg", "lkmap"],
            "description": "The file.\n`lkmap`: Lorkarium file."
        });
        assert_eq!(portable(schema), expected);
    }

    #[test]
    fn one_of_tagged_objects_becomes_any_of_with_a_one_value_enum_tag() {
        let tagged = |op: &str| {
            json!({ "type": "object", "required": ["op"],
                "properties": { "op": { "type": "string", "const": op } } })
        };
        let schema =
            json!({ "type": "array", "items": { "oneOf": [tagged("add"), tagged("remove")] } });
        let portable_tag = |op: &str| {
            json!({ "type": "object", "required": ["op"],
                "properties": { "op": { "type": "string", "enum": [op] } } })
        };
        let expected = json!({ "type": "array",
            "items": { "anyOf": [portable_tag("add"), portable_tag("remove")] } });
        assert_eq!(portable(schema), expected);
    }

    #[test]
    fn format_disappears_but_a_property_named_format_stays() {
        let schema = json!({
            "type": "object",
            "properties": {
                "format": { "type": "string", "enum": ["png"] },
                "x": { "type": "number", "format": "float" }
            }
        });
        let expected = json!({
            "type": "object",
            "properties": {
                "format": { "type": "string", "enum": ["png"] },
                "x": { "type": "number" }
            }
        });
        assert_eq!(portable(schema), expected);
    }

    #[test]
    fn an_array_always_has_items() {
        let schema = json!({ "type": ["array", "null"] });
        assert_eq!(portable(schema), json!({ "type": "array", "items": {} }));
    }

    #[test]
    fn a_root_object_without_properties_gets_an_empty_map() {
        let schema = json!({ "type": "object" });
        assert_eq!(
            portable(schema),
            json!({ "type": "object", "properties": {} })
        );
    }
}
