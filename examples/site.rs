//! Finishes the website for publishing, after `trunk build` has written it to a folder (`dist`):
//! fills the landing page's site placeholders from `data/site.toml`, writes the unit database
//! and the playtest scenarios as plain pages in their own folders (`units/`, `scenarios/`), so
//! search engines read them without running the game, adds the visitor-count script to every
//! page, writes the privacy page and the owner's page of player counts, and writes `sitemap.xml` and `robots.txt`.
//!
//! `cargo run --example site -- dist [last-modified date, as 2026-12-06]`
use std::path::PathBuf;

use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::site::{into_folder, site};

/// The site's pages, for the sitemap, relative to its address; the last only with accounts on.
const PAGES: [&str; 5] = ["", "units/", "scenarios/", "privacy/", "ratings/"];

fn main() {
    let mut args = std::env::args().skip(1);
    let dist = PathBuf::from(args.next().expect("the built site's folder, as dist"));
    let last_modified = args.next();
    let site = site();

    let landing = dist.join("index.html");
    let html = std::fs::read_to_string(&landing).expect("the built site has index.html");
    let db = BlueprintDb::standard();
    let filled = site.fill_landing(&html);
    assert!(filled.contains("rel=\"canonical\""), "index.html has no <!--__SITE_HEAD__--> to fill");
    assert!(filled.contains("data-goatcounter"), "index.html has no <!--__SITE_COUNTER__--> to fill");
    assert!(filled.contains("data-counts=\"on\""), "index.html has no player-counts.js to turn on");
    // The unit data this build plays, so the replay vault can mark replays it no longer plays.
    assert!(filled.contains("__UNITS_HASH__"), "index.html has no __UNITS_HASH__ to fill");
    let units = sim_engine::replay_vault::units_hex(db.content_hash());
    let filled = filled.replace("__UNITS_HASH__", &units);
    // The same for the shared replays' pages (server/src/replays.ts).
    std::fs::write(dist.join("units-hash.txt"), &units).expect("units-hash.txt saves");
    std::fs::write(&landing, filled).expect("index.html saves");

    // Quick Match's switch: without the file the server has none, and then the page's script goes too.
    if site.quick_match.on {
        std::fs::write(dist.join("quick-match.json"), site.quick_match.json(db.content_hash())).expect("quick-match.json saves");
    } else {
        for file in ["quick-match.json", "quick-match.js"] {
            let _ = std::fs::remove_file(dist.join(file));
        }
    }

    // The same for accounts: the file tells the server that there are some.
    if site.accounts.on {
        std::fs::write(dist.join("accounts.json"), "{}").expect("accounts.json saves");
        std::fs::create_dir_all(dist.join("ratings")).expect("page folder can be made");
        std::fs::write(dist.join("ratings/index.html"), site.with_counter(&site.ratings_page(&db))).expect("page saves");
    } else {
        let _ = std::fs::remove_file(dist.join("accounts.json"));
        let _ = std::fs::remove_dir_all(dist.join("ratings"));
    }

    let pages = [
        ("units", sim_engine::unit_database::page(&db)),
        ("scenarios", sim_engine::scenario_page::page(&sim_engine::sim::playtest_scenarios::all(), &db)),
    ];
    for (folder, page) in pages {
        let folder = dist.join(folder);
        std::fs::create_dir_all(&folder).expect("page folder can be made");
        std::fs::write(folder.join("index.html"), site.with_counter(&into_folder(&page))).expect("page saves");
    }

    // The owner's own look at the counts is not a visit, so that page counts nothing.
    for (folder, page) in [("privacy", site.with_counter(&site.privacy_page())), ("counts", site.counts_page(&db))] {
        std::fs::create_dir_all(dist.join(folder)).expect("page folder can be made");
        std::fs::write(dist.join(folder).join("index.html"), page).expect("page saves");
    }

    std::fs::write(dist.join("sitemap.xml"), site.sitemap(&PAGES[..PAGES.len() - usize::from(!site.accounts.on)], last_modified.as_deref())).expect("sitemap saves");
    std::fs::write(dist.join("robots.txt"), site.robots()).expect("robots.txt saves");
    println!("{} finished in {}: landing page filled, units/, scenarios/, privacy/, counts/, sitemap.xml, robots.txt", site.name, dist.display());
}
