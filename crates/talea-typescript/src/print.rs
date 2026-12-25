//! Scrittura in TypeScript: dichiarazioni dei tipi e controlli dei valori ricevuti.

use crate::shape::{Declaration, Field, Shape};

/// Dichiarazione esportata di un tipo.
pub fn declaration(name: &str, declaration: &Declaration) -> String {
    let comment = comment(declaration.description.as_deref(), "");
    match &declaration.shape {
        Shape::Object(fields) if !fields.is_empty() => {
            let fields = concat(fields, interface_field);
            format!("{comment}export interface {name} {{\n{fields}}}\n")
        }
        Shape::OneOf(choices) => {
            let choices = concat(choices, |choice| format!("\n  | {}", type_of(choice)));
            format!("{comment}export type {name} ={choices};\n")
        }
        shape => format!("{comment}export type {name} = {};\n", type_of(shape)),
    }
}

/// Voce della mappa di tutte le operazioni.
pub fn operation_types(name: &str, input: &str, output: &Shape) -> String {
    let output = type_of(output);
    format!("  readonly '{name}': {{ readonly input: {input}; readonly output: {output} }};\n")
}

/// Voce della mappa dei controlli delle risposte.
pub fn operation_guard(name: &str, output: &Shape) -> String {
    match output {
        Shape::Named(output) => format!("  '{name}': is{output},\n"),
        output => {
            let (kind, check) = (type_of(output), check(output, "value"));
            format!("  '{name}': (value): value is {kind} => {check},\n")
        }
    }
}

fn interface_field(field: &Field) -> String {
    let comment = comment(field.description.as_deref(), "  ");
    format!("{comment}  {};\n", field_type(field))
}

fn field_type(field: &Field) -> String {
    let optional = if field.required { "" } else { "?" };
    format!(
        "readonly {}{optional}: {}",
        field.name,
        type_of(&field.shape)
    )
}

fn type_of(shape: &Shape) -> String {
    match shape {
        Shape::Named(name) => name.clone(),
        Shape::Text => "string".to_owned(),
        Shape::Number => "number".to_owned(),
        Shape::Boolean => "boolean".to_owned(),
        Shape::Null => "null".to_owned(),
        Shape::Constant(text) => format!("'{text}'"),
        Shape::List(item) => format!("ReadonlyArray<{}>", type_of(item)),
        Shape::Object(fields) if fields.is_empty() => "Record<string, never>".to_owned(),
        Shape::Object(fields) => format!("{{ {} }}", join(fields, "; ", field_type)),
        Shape::OneOf(choices) => join(choices, " | ", type_of),
    }
}

/// Funzione che riconosce un tipo in un valore di cui non si sa nulla.
pub fn guard(name: &str, declaration: &Declaration) -> String {
    let check = check(&declaration.shape, "value");
    format!("export function is{name}(value: unknown): value is {name} {{\n  return {check};\n}}\n")
}

fn check(shape: &Shape, value: &str) -> String {
    match shape {
        Shape::Named(name) => format!("is{name}({value})"),
        Shape::Text => format!("typeof {value} === 'string'"),
        Shape::Number => format!("typeof {value} === 'number'"),
        Shape::Boolean => format!("typeof {value} === 'boolean'"),
        Shape::Null => format!("{value} === null"),
        Shape::Constant(text) => format!("{value} === '{text}'"),
        Shape::List(item) => {
            let check = check(item, "item");
            format!("Array.isArray({value}) && {value}.every((item: unknown) => {check})")
        }
        Shape::Object(fields) => {
            let fields = concat(fields, |field| {
                format!(" &&\n    {}", field_check(field, value))
            });
            format!("isRecord({value}){fields}")
        }
        Shape::OneOf(choices) => {
            let choices = join(choices, " ||\n    ", |choice| {
                format!("({})", check(choice, value))
            });
            format!("({choices})")
        }
    }
}

fn field_check(field: &Field, value: &str) -> String {
    let value = format!("{value}.{}", field.name);
    let check = check(&field.shape, &value);
    if field.required {
        check
    } else {
        format!("({value} === undefined || {check})")
    }
}

fn comment(description: Option<&str>, indent: &str) -> String {
    let Some(description) = description else {
        return String::new();
    };
    let lines: Vec<_> = description.lines().collect();
    let lines = concat(&lines, |line| {
        format!("{}\n", format!("{indent} * {line}").trim_end())
    });
    format!("{indent}/**\n{lines}{indent} */\n")
}

fn concat<T>(items: &[T], print: impl Fn(&T) -> String) -> String {
    join(items, "", print)
}

fn join<T>(items: &[T], separator: &str, print: impl Fn(&T) -> String) -> String {
    items.iter().map(print).collect::<Vec<_>>().join(separator)
}
