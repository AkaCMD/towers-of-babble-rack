mod catalog;
mod effects;
mod level_mods;
mod split;
mod ui;

use std::{env, path::PathBuf};

use anyhow::{Context, Result, bail, ensure};
use catalog::{Catalog, Initials, Rack};
use split::{SplitOrder, Splits};

const DATA_DIR: &str =
    r"D:\Applications\Steam\steamapps\common\Towers of Babble\TowersOfBabble_Data\StreamingAssets";
const USAGE: &str = "tobr [--data-dir PATH] [--query LETTERS | --split LETTERS]\n\
    With no query, opens the interactive TUI. --query lists words; --split lists full-rack splits.\n\
    --data-dir points to the game's StreamingAssets directory.";

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut path = PathBuf::from(DATA_DIR);
    let mut query = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--data-dir") => path = args.next().context("--data-dir requires a path")?.into(),
            Some(option @ ("--query" | "--split")) => {
                ensure!(
                    query.is_none(),
                    "Specify only one of --query or --split, once"
                );
                let letters = args
                    .next()
                    .with_context(|| format!("{option} requires a string of letters"))?;
                let rack = Rack::parse(letters.to_str().context("Expected letters A-Z")?)?;
                query = Some((rack, option == "--split"));
            }
            _ => bail!("Unknown argument: {}\n{USAGE}", arg.to_string_lossy()),
        }
    }

    let catalog = Catalog::load(&path).with_context(|| {
        format!(
            "Could not load the game catalog. Use --data-dir to specify StreamingAssets (current: {}).",
            path.display()
        )
    })?;
    let Some((rack, split)) = query else {
        return ui::start(&catalog);
    };
    let candidates = catalog.search(&rack);
    if split {
        let result = Splits::search(
            &rack,
            &candidates,
            SplitOrder::FewestFirst,
            &Initials::default(),
        );
        for group in result.groups {
            let words: Vec<_> = group
                .iter()
                .map(|e| format!("{} [{}]", e.word().to_ascii_uppercase(), e.kind().label()))
                .collect();
            println!("{}", words.join(" + "));
        }
        if let Some(notice) = result.end.notice() {
            eprintln!("{notice}");
        }
    } else {
        for entry in candidates {
            println!(
                "{}\t{}\t{}",
                entry.word().to_ascii_uppercase(),
                entry.kind().label(),
                entry.summary()
            );
        }
    }
    Ok(())
}
