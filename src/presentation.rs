//! Human-readable output. Commands and hooks have separate JSON contracts.
use serde_json::Value;
use std::{
    env,
    io::{self, IsTerminal},
};

pub fn title(args: &clap::ArgMatches) -> String {
    let Some((group, sub)) = args.subcommand() else {
        return "Harness".into();
    };
    match (group, sub.subcommand_name()) {
        ("setup", _) => "Harness ready".into(),
        ("doctor", _) => "Harness status".into(),
        (group, Some(action)) => label(&format!("{group} {action}")),
        _ => label(group),
    }
}

fn label(name: &str) -> String {
    let mut s = name.replace(['_', '-'], " ");
    if let Some(first) = s.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    s
}

pub fn print(title: &str, data: &Value, plain: bool) {
    let color = !plain && io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none();
    let marker = if color { "\x1b[32m✓\x1b[0m" } else { "OK" };
    println!("{marker} {title}");
    show(data, 1);
}

fn show(value: &Value, depth: usize) {
    let indent = "  ".repeat(depth);
    match value {
        Value::Object(fields) => {
            let width = fields.keys().map(String::len).max().unwrap_or(0).min(24);
            for (name, item) in fields {
                let key = label(name);
                match item {
                    Value::Null => {}
                    Value::String(s) if name == "content" => println!("\n{}", s.trim_end()),
                    Value::Array(_) | Value::Object(_) => {
                        println!("{indent}{key}");
                        show(item, depth + 1);
                    }
                    _ => println!("{indent}{key:width$}  {}", scalar(item)),
                }
            }
        }
        Value::Array(items) if items.is_empty() => println!("{indent}None"),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                if index > 0 && item.is_object() {
                    println!();
                }
                show(item, depth);
            }
        }
        _ => println!("{indent}{}", scalar(value)),
    }
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        _ => value.to_string(),
    }
}
