mod catalog;
mod effects;
mod split;
mod ui;

use std::{env, path::PathBuf};

use anyhow::{Context, Result, bail, ensure};
use catalog::{Catalog, Initials, Rack};
use split::{SplitOrder, Splits};

const DATA_DIR: &str =
    r"D:\Applications\Steam\steamapps\common\Towers of Babble\TowersOfBabble_Data\StreamingAssets";
const USAGE: &str = "tobr [--data-dir PATH] [--query LETTERS | --split LETTERS]\n\
    默认启动 TUI。--query 输出单词；--split 输出用完全部字母的多词组合。\n\
    --data-dir 指向游戏的 StreamingAssets。";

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
            Some("--data-dir") => path = args.next().context("--data-dir 需要路径")?.into(),
            Some(option @ ("--query" | "--split")) => {
                ensure!(
                    query.is_none(),
                    "--query 与 --split 只能指定一次，不能同时使用"
                );
                let letters = args
                    .next()
                    .with_context(|| format!("{option} 需要字母串"))?;
                let rack = Rack::parse(letters.to_str().context("参数需要英文字母")?)?;
                query = Some((rack, option == "--split"));
            }
            _ => bail!("未知参数：{}\n{USAGE}", arg.to_string_lossy()),
        }
    }

    let catalog = Catalog::load(&path).with_context(|| {
        format!(
            "无法加载游戏词库，请使用 --data-dir 指向 StreamingAssets（当前：{}）",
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
