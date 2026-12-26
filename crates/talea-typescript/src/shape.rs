//! Lettura degli schemi prodotti da `schemars`.
//!
//! Copre solo i costrutti usati dalle operazioni: uno nuovo ferma la generazione invece di
//! produrre tipi sbagliati.

use serde_json::{Map, Value};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GenerationError {
    #[error("{context}: unsupported schema {schema}")]
    Unsupported { context: String, schema: Value },
    #[error("{name} has a different shape when it is received and when it is sent")]
    Ambiguous { name: String },
}

/// Forma di un valore, indipendente dal linguaggio.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Named(String),
    Text,
    Number,
    Boolean,
    Null,
    Constant(String),
    List(Box<Shape>),
    Object(Vec<Field>),
    OneOf(Vec<Shape>),
}

impl Shape {
    /// Vero se le due forme coincidono quando nessun campo viene omesso.
    pub fn is_same_with_every_field(&self, other: &Self) -> bool {
        let are_same = |one: &[Self], other: &[Self]| {
            let mut pairs = one.iter().zip(other);
            one.len() == other.len()
                && pairs.all(|(one, other)| one.is_same_with_every_field(other))
        };
        match (self, other) {
            (Self::Object(one), Self::Object(other)) => {
                let mut pairs = one.iter().zip(other);
                one.len() == other.len()
                    && pairs.all(|(one, other)| {
                        one.name == other.name && one.shape.is_same_with_every_field(&other.shape)
                    })
            }
            (Self::List(one), Self::List(other)) => one.is_same_with_every_field(other),
            (Self::OneOf(one), Self::OneOf(other)) => are_same(one, other),
            _ => self == other,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub description: Option<String>,
    pub required: bool,
    pub shape: Shape,
}

/// Tipo con un nome, come verrà scritto in TypeScript.
#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub description: Option<String>,
    pub shape: Shape,
}

pub fn read_declaration(name: &str, schema: &Value) -> Result<Declaration, GenerationError> {
    Ok(Declaration {
        description: description(schema),
        shape: read_shape(name, schema)?,
    })
}

pub fn read_shape(context: &str, schema: &Value) -> Result<Shape, GenerationError> {
    let unsupported = || GenerationError::Unsupported {
        context: context.to_owned(),
        schema: schema.clone(),
    };
    let object = schema.as_object().ok_or_else(unsupported)?;
    if let Some(reference) = object.get("$ref") {
        let name = reference
            .as_str()
            .and_then(|path| path.strip_prefix("#/$defs/"));
        return name
            .map(|name| Shape::Named(name.to_owned()))
            .ok_or_else(unsupported);
    }
    if let Some(constant) = object.get("const") {
        return constant
            .as_str()
            .map(|text| Shape::Constant(text.to_owned()))
            .ok_or_else(unsupported);
    }
    if let Some(values) = object.get("enum").and_then(Value::as_array) {
        let constant = |value: &Value| value.as_str().map(|text| Shape::Constant(text.to_owned()));
        return values
            .iter()
            .map(constant)
            .collect::<Option<_>>()
            .map(Shape::OneOf)
            .ok_or_else(unsupported);
    }
    if let Some(choices) = object.get("oneOf").or_else(|| object.get("anyOf")) {
        let choices = choices.as_array().ok_or_else(unsupported)?;
        return choices
            .iter()
            .map(|choice| read_shape(context, choice))
            .collect::<Result<_, _>>()
            .map(Shape::OneOf);
    }
    match object.get("type") {
        Some(Value::String(kind)) => read_typed(context, kind, object),
        // `Option` di un tipo semplice: ["string", "null"].
        Some(Value::Array(kinds)) => kinds
            .iter()
            .map(|kind| read_typed(context, kind.as_str().ok_or_else(unsupported)?, object))
            .collect::<Result<_, _>>()
            .map(Shape::OneOf),
        _ => Err(unsupported()),
    }
}

fn read_typed(
    context: &str,
    kind: &str,
    object: &Map<String, Value>,
) -> Result<Shape, GenerationError> {
    match kind {
        "string" => Ok(Shape::Text),
        "integer" | "number" => Ok(Shape::Number),
        "boolean" => Ok(Shape::Boolean),
        "null" => Ok(Shape::Null),
        "array" if object.contains_key("items") => Ok(Shape::List(Box::new(read_shape(
            context,
            &object["items"],
        )?))),
        "object" => read_fields(context, object).map(Shape::Object),
        _ => Err(GenerationError::Unsupported {
            context: context.to_owned(),
            schema: Value::Object(object.clone()),
        }),
    }
}

fn read_fields(context: &str, object: &Map<String, Value>) -> Result<Vec<Field>, GenerationError> {
    let required = |name: &str| {
        object
            .get("required")
            .and_then(Value::as_array)
            .is_some_and(|names| names.iter().any(|required| required == name))
    };
    let properties = object.get("properties").and_then(Value::as_object);
    properties
        .into_iter()
        .flatten()
        .map(|(name, schema)| {
            Ok(Field {
                name: name.clone(),
                description: description(schema),
                required: required(name),
                shape: read_shape(&format!("{context}.{name}"), schema)?,
            })
        })
        .collect()
}

fn description(schema: &Value) -> Option<String> {
    schema
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_owned)
}
