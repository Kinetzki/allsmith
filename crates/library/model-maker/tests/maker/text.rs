use allsmith_electronics_model::{DataSheet, DataSheetKind, data_sheet_kinds};
use allsmith_model_maker::lines;
use allsmith_model_reader::read_again;
use serde_json::{Value, json};

/// A common part, and that part with every other choice, without each value and several values that it need not have, and
/// with the smallest and the largest number for each.
fn variants(kind: &DataSheetKind) -> Vec<DataSheet> {
    let usual = serde_json::to_value(kind.usual()).unwrap();
    let mut variants = vec![usual.clone()];
    for field in &kind.fields {
        let mut others: Vec<Value> = field.choices.iter().map(|choice| json!(choice)).collect();
        if field.is_optional {
            others.push(Value::Null);
        }
        others.extend(match &field.usual {
            Value::Bool(usual) => vec![json!(!usual)],
            Value::Number(_) => vec![json!(0.0), json!(1e-15), json!(1e15)],
            _ => Vec::new(),
        });
        variants.extend(others.into_iter().map(|other| {
            let mut variant = usual.clone();
            variant[field.name] = other;
            variant
        }));
    }
    let mut fewer = usual;
    for field in kind.fields.iter().rev().filter(|field| field.is_optional) {
        fewer[field.name] = Value::Null;
        variants.push(fewer.clone());
    }
    let values = variants.into_iter().map(|variant| serde_json::from_value::<DataSheet>(variant).unwrap());
    values.filter(|values| values.check().is_ok()).collect()
}

#[test]
fn t_makemodel_01_the_reader_accepts_each_kind_as_it_is() {
    for kind in data_sheet_kinds() {
        let variants = variants(&kind);
        assert!(variants.len() > kind.fields.len(), "{}", kind.kind);
        for values in variants {
            let lines = lines(&values);
            let name = lines[0].split(' ').nth(1).unwrap();
            assert_eq!(name, kind.kind);
            let read = read_again(name, &lines).unwrap_or_else(|refused| panic!("{refused}\n{lines:#?}"));
            assert_eq!(read.pins, values.pins());
            assert_eq!(read.lines, lines);
            assert_eq!((read.needs.len(), read.presets.len()), (0, 0));
        }
    }
}
