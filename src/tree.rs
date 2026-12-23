//! Directory listing that imitates `tree(1)` output used by Unix pass.
//!
//! Windows does not ship `tree` with the same flags, so this module draws the
//! store itself. Dot-files such as `.gpg-id` are hidden, matching `tree`'s
//! default. The `.gpg` suffix is stripped from entry names.

use std::fs;
use std::path::Path;

use crate::console;
use crate::error::{PassError, Result};

const BLUE: &str = "\x1b[34m";
const BOLD: &str = "\x1b[1m";
const RESET: &str = "\x1b[0m";

pub fn print_store(root: &Path, title: &str) -> Result<()> {
    println!("{title}");
    let children = list_children(root, None)?;
    print_children(&children, "")?;
    Ok(())
}

pub fn print_find(root: &Path, terms: &[String]) -> Result<()> {
    println!("Search Terms: {}", terms.join(","));
    let children = list_children(root, Some(terms))?;
    print_children(&children, "")?;
    Ok(())
}

struct Node {
    name: String,
    is_dir: bool,
    children: Vec<Node>,
}

fn list_children(dir: &Path, terms: Option<&[String]>) -> Result<Vec<Node>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut nodes = Vec::new();
    let entries = fs::read_dir(dir)
        .map_err(|e| PassError::io(format!("Could not list {}", dir.display()), e))?;
    for entry in entries {
        let entry = entry.map_err(|e| PassError::io("Could not read directory entry", e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let is_dir = path.is_dir();
        if is_dir {
            let children = list_children(&path, terms)?;
            let self_match = terms.map(|t| matches_terms(&name, t)).unwrap_or(true);
            if terms.is_some() && children.is_empty() && !self_match {
                continue;
            }
            if terms.is_some() && children.is_empty() && self_match {
                // `--matchdirs` keeps a matching directory even if empty of matches.
            }
            if terms.is_none() || !children.is_empty() || self_match {
                nodes.push(Node {
                    name,
                    is_dir: true,
                    children,
                });
            }
        } else if name.to_ascii_lowercase().ends_with(".gpg") {
            let display = name[..name.len() - 4].to_string();
            if terms.map(|t| matches_terms(&display, t)).unwrap_or(true) {
                nodes.push(Node {
                    name: display,
                    is_dir: false,
                    children: Vec::new(),
                });
            }
        }
    }
    nodes.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(nodes)
}

fn matches_terms(name: &str, terms: &[String]) -> bool {
    let lower = name.to_lowercase();
    terms
        .iter()
        .any(|term| lower.contains(&term.to_lowercase()))
}

fn print_children(nodes: &[Node], prefix: &str) -> Result<()> {
    let color = console::use_color();
    for (index, node) in nodes.iter().enumerate() {
        let last = index + 1 == nodes.len();
        let branch = if last { "└── " } else { "├── " };
        let name = if color && node.is_dir {
            format!("{BLUE}{BOLD}{}{RESET}", node.name)
        } else {
            node.name.clone()
        };
        println!("{prefix}{branch}{name}");
        if node.is_dir {
            let next = format!("{prefix}{}", if last { "    " } else { "│   " });
            print_children(&node.children, &next)?;
        }
    }
    Ok(())
}
