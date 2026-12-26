//! Genera la parte TypeScript delle operazioni: tipi e controlli delle risposte.
//!
//! L'interfaccia riceve dati dall'esterno, cioè dal motore: i controlli generati garantiscono che
//! abbiano davvero la forma attesa, anche se una scheda del browser è rimasta aperta mentre il
//! servizio veniva aggiornato.

mod print;
mod shape;

use std::collections::BTreeMap;
use std::path::PathBuf;

use schemars::generate::{SchemaGenerator, SchemaSettings};
use schemars::{JsonSchema, Schema};
use serde_json::Value;
use talea_app::{Operation, OperationVisitor, RepositoryChange, operations};
use talea_core::{AppError, Risk};

pub use shape::GenerationError;
use shape::{Declaration, Shape, read_declaration, read_shape};

const HEADER: &str = "\
// File generato da `npm run generate`: non modificarlo a mano.
// Nasce dalle operazioni in crates/talea-app/src/operations.
";

const RECORD_GUARD: &str = "\
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
";

const OPERATIONS_START: &str = "\
/** Input e output di ogni operazione, per nome. */
export interface Operations {
";

const CHANGING_START: &str = "\
/** Operazioni che possono cambiare qualcosa. */
export type ChangingOperation =
";

const OUTPUT_GUARDS_START: &str = "\
/** Controllo della risposta di ogni operazione. */
export const outputGuards: {
  readonly [N in keyof Operations]: (value: unknown) => value is Operations[N]['output'];
} = {
";

/// File letto dall'interfaccia.
pub fn output_file() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../ui/src/generated/api.ts"
    ))
}

pub fn generate() -> Result<String, GenerationError> {
    let mut schemas = Schemas {
        received: SchemaSettings::draft2020_12()
            .for_serialize()
            .into_generator(),
        sent: SchemaSettings::draft2020_12()
            .for_deserialize()
            .into_generator(),
        operations: Vec::new(),
    };
    // Arrivano all'interfaccia senza essere la risposta di un'operazione.
    schemas.received.subschema_for::<AppError>();
    schemas.received.subschema_for::<RepositoryChange>();
    operations::visit_all(&mut schemas);

    let received = read_definitions(&mut schemas.received)?;
    let sent = read_definitions(&mut schemas.sent)?;
    let guards = received
        .iter()
        .map(|(name, declaration)| print::guard(name, declaration));
    let guards: Vec<_> = [RECORD_GUARD.to_owned()]
        .into_iter()
        .chain(guards)
        .collect();
    let types: Vec<_> = merge(received.clone(), sent)?
        .iter()
        .map(|(name, declaration)| print::declaration(name, declaration))
        .collect();

    let mut types_by_name = Vec::new();
    let mut guards_by_name = Vec::new();
    for operation in &schemas.operations {
        let input = type_name(operation.name, &operation.input)?;
        let output = read_shape(operation.name, operation.output.as_value())?;
        types_by_name.push(print::operation_types(operation.name, &input, &output));
        guards_by_name.push(print::operation_guard(operation.name, &output));
    }
    let changing = schemas.operations.iter();
    let changing = changing.filter(|operation| operation.risk != Risk::Read);
    let changing: Vec<_> = changing
        .map(|operation| format!("  | '{}'", operation.name))
        .collect();
    Ok([
        HEADER.to_owned(),
        types.join("\n"),
        format!("{OPERATIONS_START}{}}}\n", types_by_name.concat()),
        format!("{CHANGING_START}{};\n", changing.join("\n")),
        guards.join("\n"),
        format!("{OUTPUT_GUARDS_START}{}}};\n", guards_by_name.concat()),
    ]
    .join("\n"))
}

/// Schemi dei valori che l'interfaccia riceve e di quelli che invia.
struct Schemas {
    received: SchemaGenerator,
    sent: SchemaGenerator,
    operations: Vec<OperationSchemas>,
}

struct OperationSchemas {
    name: &'static str,
    risk: Risk,
    input: Schema,
    output: Schema,
}

impl OperationVisitor for Schemas {
    fn visit<O: Operation>(&mut self) {
        self.operations.push(OperationSchemas {
            name: O::NAME,
            risk: O::RISK,
            input: reference_to::<O>(&mut self.sent),
            output: reference_to::<O::Output>(&mut self.received),
        });
    }
}

fn reference_to<T: JsonSchema>(generator: &mut SchemaGenerator) -> Schema {
    generator.subschema_for::<T>()
}

type Declarations = BTreeMap<String, Declaration>;

fn read_definitions(generator: &mut SchemaGenerator) -> Result<Declarations, GenerationError> {
    generator
        .take_definitions(true)
        .into_iter()
        .map(|(name, schema)| Ok((name.clone(), read_declaration(&name, &schema)?)))
        .collect()
}

/// Unisce i due gruppi: un tipo presente in entrambi deve avere una sola forma. Un campo che inviando si può
/// omettere arriva invece sempre: vale questa, così ciò che si riceve si può rimandare com'è.
fn merge(mut received: Declarations, sent: Declarations) -> Result<Declarations, GenerationError> {
    for (name, declaration) in sent {
        match received.get(&name) {
            Some(existing) if existing.shape.is_same_with_every_field(&declaration.shape) => {}
            Some(_) => return Err(GenerationError::Ambiguous { name }),
            None => {
                received.insert(name, declaration);
            }
        }
    }
    Ok(received)
}

fn type_name(operation: &str, schema: &Schema) -> Result<String, GenerationError> {
    let schema: &Value = schema.as_value();
    match read_shape(operation, schema)? {
        Shape::Named(name) => Ok(name),
        _ => Err(GenerationError::Unsupported {
            context: operation.to_owned(),
            schema: schema.clone(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{generate, output_file};

    #[test]
    fn generated_file_matches_the_operations() {
        let current = std::fs::read_to_string(output_file()).unwrap_or_default();
        assert!(
            current == generate().unwrap(),
            "run `npm run generate` and commit the result"
        );
    }
}
